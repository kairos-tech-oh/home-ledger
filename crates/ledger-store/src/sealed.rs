//! Encryption of everything the app stores: the ledger on every backend, the
//! history and snapshot objects shared through it, and the local files.
//!
//! A sealed file is
//!
//! ```text
//! HLSEAL1\n | header length (u32, big endian) | header JSON | ciphertext
//! ```
//!
//! The ciphertext is XChaCha20-Poly1305 under a random 256-bit data key, with
//! the magic, length and header as associated data, so tampering with any of
//! them, or with the ciphertext, fails to open rather than reading wrong.
//!
//! The header carries the data key twice, wrapped: once under a key stretched
//! from the passphrase with Argon2id, once under one stretched from a recovery
//! code. That is how a second machine, or a forgotten passphrase, opens the
//! same data: nothing but the passphrase or the code is needed. Each machine
//! keeps the unwrapped data key in its OS keychain so it is not asked again.
//!
//! A file that does not start with the magic is plain JSON. With encryption
//! off it reads as it is. With it on, a plain copy in a store is refused
//! ([`StoreError::Unsealed`]): anyone able to write to the store could
//! otherwise replace the sealed ledger with one of their own, which would be
//! believed and then sealed as genuine by the next edit. Plain data is read
//! only while encryption is being turned on ([`Vault::migrating`]), and from
//! this machine's own files ([`Vault::open_local`]), which predate the key
//! and which nobody but this machine's user can write. Once on, nothing is
//! written plain again.

use crate::store::{
    Capabilities, Expect, Health, Saved, Shelf, Snapshot, Store, StoreError, StoreId, StoreKind,
    Version,
};
use async_trait::async_trait;
use chacha20poly1305::aead::rand_core::RngCore;
use chacha20poly1305::aead::{Aead, KeyInit, OsRng, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, RwLock};
use zeroize::Zeroizing;

pub const MAGIC: &[u8; 8] = b"HLSEAL1\n";
const KEY_AAD: &[u8] = b"home-ledger data key v1";

/// Argon2id cost. Stored with each wrapped key, so it can be raised later
/// without stranding data sealed under the old figure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kdf {
    pub memory_kib: u32,
    pub passes: u32,
    pub lanes: u32,
}

impl Kdf {
    /// Limits on the cost a file may ask for. The figures come from the file's
    /// own header, so without these a crafted file could ask for terabytes of
    /// memory or years of hashing. Generous: four times the memory and five
    /// times the passes of [`Kdf::STANDARD`], so the figure can still be raised.
    const MAX_MEMORY_KIB: u32 = 256 * 1024;
    const MAX_PASSES: u32 = 16;
    const MAX_LANES: u32 = 8;

    /// Argon2 parameters for this cost, or None when it is out of bounds.
    fn params(self) -> Option<argon2::Params> {
        if self.lanes == 0
            || self.lanes > Self::MAX_LANES
            || self.passes == 0
            || self.passes > Self::MAX_PASSES
            || self.memory_kib > Self::MAX_MEMORY_KIB
        {
            return None;
        }
        argon2::Params::new(self.memory_kib, self.passes, self.lanes, Some(32)).ok()
    }

    /// About half a second on a laptop: slow enough that guessing passphrases
    /// costs real time, quick enough that unlocking does not.
    pub const STANDARD: Kdf = Kdf {
        memory_kib: 64 * 1024,
        passes: 3,
        lanes: 1,
    };
}

/// The data key under one secret.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wrapped {
    pub salt: String,
    pub nonce: String,
    pub key: String,
}

/// Everything needed to recover the data key from the passphrase or the code.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Envelope {
    pub v: u32,
    /// Counts changes of passphrase or recovery code under the same data key.
    /// A machine that meets a higher one takes it up, so it never writes the
    /// retired passphrase back into what it saves. Absent, and 0, before the
    /// first change.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rev: u32,
    /// Names the data key, so a machine knows whether the key it holds opens
    /// a file, without trying.
    pub key_id: String,
    pub kdf: Kdf,
    pub passphrase: Wrapped,
    pub recovery: Wrapped,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

#[derive(Serialize, Deserialize)]
struct Header {
    v: u32,
    envelope: Envelope,
    nonce: String,
}

/// An unwrapped data key. Its bytes are wiped when it is dropped.
pub struct Key {
    pub id: String,
    bytes: Zeroizing<[u8; 32]>,
    pub envelope: Envelope,
}

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Key")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SealError {
    #[error("that passphrase does not open this ledger")]
    WrongPassphrase,
    #[error("that recovery code does not open this ledger")]
    WrongRecoveryCode,
    #[error("a passphrase needs at least {0} characters")]
    TooShort(usize),
    #[error("the encrypted data is damaged or has been altered")]
    Damaged,
}

pub const PASSPHRASE_MIN: usize = 10;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect()
}

fn random<const N: usize>() -> [u8; N] {
    let mut out = [0u8; N];
    OsRng.fill_bytes(&mut out);
    out
}

/// The secret stretched into a key, or None when the cost or the salt is
/// not one this app would have written: both can come from a file's header.
fn stretch(secret: &[u8], salt: &[u8], kdf: Kdf) -> Option<Zeroizing<[u8; 32]>> {
    if salt.len() != 16 {
        return None;
    }
    let argon = argon2::Argon2::new(
        argon2::Algorithm::Argon2id,
        argon2::Version::V0x13,
        kdf.params()?,
    );
    let mut out = Zeroizing::new([0u8; 32]);
    argon.hash_password_into(secret, salt, out.as_mut()).ok()?;
    Some(out)
}

fn wrap(data_key: &[u8; 32], secret: &[u8], kdf: Kdf) -> Wrapped {
    let salt: [u8; 16] = random();
    let nonce: [u8; 24] = random();
    let kek = stretch(secret, &salt, kdf).expect("a cost this app chose and a 16-byte salt");
    let cipher = XChaCha20Poly1305::new(kek.as_ref().into());
    let key = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: data_key,
                aad: KEY_AAD,
            },
        )
        .expect("encrypting 32 bytes cannot fail");
    Wrapped {
        salt: hex(&salt),
        nonce: hex(&nonce),
        key: hex(&key),
    }
}

fn unwrap(w: &Wrapped, secret: &[u8], kdf: Kdf) -> Option<Zeroizing<[u8; 32]>> {
    let kek = stretch(secret, &unhex(&w.salt)?, kdf)?;
    let cipher = XChaCha20Poly1305::new(kek.as_ref().into());
    let nonce = unhex(&w.nonce)?;
    if nonce.len() != 24 {
        return None;
    }
    let plain = Zeroizing::new(
        cipher
            .decrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: &unhex(&w.key)?,
                    aad: KEY_AAD,
                },
            )
            .ok()?,
    );
    let mut out = Zeroizing::new([0u8; 32]);
    if plain.len() != 32 {
        return None;
    }
    out.copy_from_slice(&plain);
    Some(out)
}

// Crockford's base32: no I, L, O or U, so a code copied by hand is not misread.
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// A recovery code, as shown: 32 characters in groups of four.
fn recovery_code() -> String {
    let bytes: [u8; 20] = random();
    let mut bits: u64 = 0;
    let mut have = 0;
    let mut chars = String::new();
    for b in bytes {
        bits = (bits << 8) | u64::from(b);
        have += 8;
        while have >= 5 {
            have -= 5;
            chars.push(ALPHABET[((bits >> have) & 31) as usize] as char);
        }
    }
    chars
        .as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).unwrap())
        .collect::<Vec<_>>()
        .join("-")
}

/// A recovery code as typed: any case, with or without dashes or spaces, and
/// the letters people mistake for digits read as the digits.
pub fn normalise_recovery_code(typed: &str) -> String {
    typed
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            other => other,
        })
        .collect()
}

/// A new data key, wrapped under the passphrase and a fresh recovery code.
/// The code is returned once, to be shown once.
pub fn create(passphrase: &str, kdf: Kdf) -> Result<(Key, String), SealError> {
    if passphrase.chars().count() < PASSPHRASE_MIN {
        return Err(SealError::TooShort(PASSPHRASE_MIN));
    }
    let bytes = Zeroizing::new(random::<32>());
    let code = recovery_code();
    let envelope = Envelope {
        v: 1,
        rev: 0,
        key_id: hex(&random::<8>()),
        kdf,
        passphrase: wrap(&bytes, passphrase.as_bytes(), kdf),
        recovery: wrap(&bytes, normalise_recovery_code(&code).as_bytes(), kdf),
    };
    Ok((
        Key {
            id: envelope.key_id.clone(),
            bytes,
            envelope,
        },
        code,
    ))
}

pub fn unlock_with_passphrase(envelope: &Envelope, passphrase: &str) -> Result<Key, SealError> {
    let bytes = unwrap(&envelope.passphrase, passphrase.as_bytes(), envelope.kdf)
        .ok_or(SealError::WrongPassphrase)?;
    Ok(Key {
        id: envelope.key_id.clone(),
        bytes,
        envelope: envelope.clone(),
    })
}

pub fn unlock_with_recovery_code(envelope: &Envelope, code: &str) -> Result<Key, SealError> {
    let bytes = unwrap(
        &envelope.recovery,
        normalise_recovery_code(code).as_bytes(),
        envelope.kdf,
    )
    .ok_or(SealError::WrongRecoveryCode)?;
    Ok(Key {
        id: envelope.key_id.clone(),
        bytes,
        envelope: envelope.clone(),
    })
}

impl Key {
    /// The same data key under a new passphrase; the recovery code is kept.
    /// Everything sealed stays readable by every machine that holds the key,
    /// and once it is all sealed again under this envelope the old passphrase
    /// opens none of it.
    pub fn with_passphrase(&self, passphrase: &str) -> Result<Key, SealError> {
        if passphrase.chars().count() < PASSPHRASE_MIN {
            return Err(SealError::TooShort(PASSPHRASE_MIN));
        }
        let mut envelope = self.envelope.clone();
        envelope.passphrase = wrap(&self.bytes, passphrase.as_bytes(), envelope.kdf);
        envelope.rev += 1;
        Ok(self.under(envelope))
    }

    /// The same data key under a fresh recovery code, returned once to be
    /// shown once; the passphrase is kept and the old code stops working.
    pub fn with_new_recovery_code(&self) -> (Key, String) {
        let code = recovery_code();
        let mut envelope = self.envelope.clone();
        envelope.recovery = wrap(
            &self.bytes,
            normalise_recovery_code(&code).as_bytes(),
            envelope.kdf,
        );
        envelope.rev += 1;
        (self.under(envelope), code)
    }

    fn under(&self, envelope: Envelope) -> Key {
        Key {
            id: self.id.clone(),
            bytes: self.bytes.clone(),
            envelope,
        }
    }

    /// For the keychain, so this machine is not asked again.
    pub fn export(&self) -> String {
        hex(self.bytes.as_ref())
    }

    /// The key this machine kept. Nothing here proves it is the right one; a
    /// wrong key simply fails to open what it is used on, as damaged data does.
    pub fn import(envelope: &Envelope, exported: &str) -> Option<Key> {
        let raw = Zeroizing::new(unhex(exported)?);
        if raw.len() != 32 {
            return None;
        }
        let mut bytes = Zeroizing::new([0u8; 32]);
        bytes.copy_from_slice(&raw);
        Some(Key {
            id: envelope.key_id.clone(),
            bytes,
            envelope: envelope.clone(),
        })
    }

    pub fn seal(&self, plain: &[u8]) -> Vec<u8> {
        let nonce: [u8; 24] = random();
        let header = serde_json::to_vec(&Header {
            v: 1,
            envelope: self.envelope.clone(),
            nonce: hex(&nonce),
        })
        .expect("a header always serialises");
        let mut out = Vec::with_capacity(MAGIC.len() + 4 + header.len() + plain.len() + 16);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&(header.len() as u32).to_be_bytes());
        out.extend_from_slice(&header);
        let cipher = XChaCha20Poly1305::new(self.bytes.as_ref().into());
        let sealed = cipher
            .encrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: plain,
                    aad: &out,
                },
            )
            .expect("encryption of an in-memory buffer cannot fail");
        out.extend_from_slice(&sealed);
        out
    }

    pub fn open(&self, data: &[u8]) -> Result<Vec<u8>, SealError> {
        let (header, aad_len) = parse(data).ok_or(SealError::Damaged)?;
        if header.envelope.key_id != self.id {
            return Err(SealError::Damaged);
        }
        let nonce = unhex(&header.nonce)
            .filter(|n| n.len() == 24)
            .ok_or(SealError::Damaged)?;
        let cipher = XChaCha20Poly1305::new(self.bytes.as_ref().into());
        cipher
            .decrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: &data[aad_len..],
                    aad: &data[..aad_len],
                },
            )
            .map_err(|_| SealError::Damaged)
    }
}

pub fn is_sealed(data: &[u8]) -> bool {
    data.starts_with(MAGIC)
}

fn parse(data: &[u8]) -> Option<(Header, usize)> {
    if !is_sealed(data) || data.len() < MAGIC.len() + 4 {
        return None;
    }
    let len_at = MAGIC.len();
    let len = u32::from_be_bytes(data[len_at..len_at + 4].try_into().ok()?) as usize;
    let end = len_at + 4 + len;
    let header: Header = serde_json::from_slice(data.get(len_at + 4..end)?).ok()?;
    Some((header, end))
}

/// The envelope a sealed file carries, for unlocking it.
pub fn envelope_of(data: &[u8]) -> Option<Envelope> {
    parse(data).map(|(h, _)| h.envelope)
}

/// What this machine holds: whether new data must be sealed, and the key to
/// do it with once unlocked. Shared by every store, the outbox and the local
/// files, so one unlock opens them all.
#[derive(Default)]
pub struct Vault {
    state: RwLock<State>,
}

#[derive(Default)]
struct State {
    /// Encryption is on: nothing may be written plain.
    required: bool,
    key: Option<Arc<Key>>,
    /// The envelope of the last sealed file met without a key, so the
    /// passphrase prompt has something to unlock.
    waiting: Option<Envelope>,
    /// Encryption is being turned on, and what is stored is still plain.
    migrating: bool,
}

/// While held, plain data is read even though encryption is on. See
/// [`Vault::migrating`].
pub struct Migrating<'a>(&'a Vault);

impl Drop for Migrating<'_> {
    fn drop(&mut self) {
        self.0.state.write().unwrap().migrating = false;
    }
}

impl Vault {
    pub fn new() -> Arc<Vault> {
        Arc::new(Vault::default())
    }

    pub fn set(&self, required: bool, key: Option<Key>) {
        let mut s = self.state.write().unwrap();
        s.required = required;
        s.key = key.map(Arc::new);
        if s.key.is_some() {
            s.waiting = None;
        }
    }

    pub fn required(&self) -> bool {
        self.state.read().unwrap().required
    }

    pub fn key_id(&self) -> Option<String> {
        self.state
            .read()
            .unwrap()
            .key
            .as_ref()
            .map(|k| k.id.clone())
    }

    pub fn unlocked(&self) -> bool {
        self.state.read().unwrap().key.is_some()
    }

    /// An envelope a locked read ran into, waiting for the passphrase.
    pub fn waiting(&self) -> Option<Envelope> {
        self.state.read().unwrap().waiting.clone()
    }

    /// Plain when encryption is off; sealed when it is on; refused when it is
    /// on and this machine has not been unlocked, so nothing leaks plain.
    pub fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, StoreError> {
        let s = self.state.read().unwrap();
        match (&s.key, s.required) {
            (Some(key), true) => Ok(key.seal(plain)),
            (None, true) => Err(StoreError::Locked),
            (_, false) => Ok(plain.to_vec()),
        }
    }

    /// Lets plain data be read while encryption is on, until the guard is
    /// dropped. Only for turning encryption on, when every copy is still
    /// plain and is read once to be sealed.
    pub fn migrating(&self) -> Migrating<'_> {
        self.state.write().unwrap().migrating = true;
        Migrating(self)
    }

    /// Sealed data opened with the key, or refused and remembered for
    /// unlocking when there is none. Plain data as it is while encryption is
    /// off; refused while it is on, because plain data cannot prove who wrote
    /// it.
    pub fn open(&self, data: &[u8]) -> Result<Vec<u8>, StoreError> {
        if !is_sealed(data) {
            let s = self.state.read().unwrap();
            if s.required && !s.migrating {
                return Err(StoreError::Unsealed);
            }
            return Ok(data.to_vec());
        }
        self.open_sealed(data)
    }

    /// The same for this machine's own files: the outbox, the local history
    /// and snapshots, the bank connections. These are read plain even with
    /// encryption on, because a machine that is unlocked after encryption was
    /// turned on elsewhere still holds them plain from before, and only this
    /// machine's own user can write them.
    pub fn open_local(&self, data: &[u8]) -> Result<Vec<u8>, StoreError> {
        if !is_sealed(data) {
            return Ok(data.to_vec());
        }
        self.open_sealed(data)
    }

    fn open_sealed(&self, data: &[u8]) -> Result<Vec<u8>, StoreError> {
        let key = self.state.read().unwrap().key.clone();
        let found = envelope_of(data);
        match (key, found) {
            (Some(key), Some(envelope)) if envelope.key_id == key.id => {
                let plain = key
                    .open(data)
                    .map_err(|e| StoreError::Corrupt(e.to_string()))?;
                // It opened under this key, so its header is genuine: a newer
                // one means the passphrase or recovery code was changed
                // elsewhere, and what this machine seals from now on carries it.
                if envelope.rev > key.envelope.rev {
                    let mut s = self.state.write().unwrap();
                    if s.key
                        .as_ref()
                        .is_some_and(|k| k.envelope.rev < envelope.rev)
                    {
                        s.key = Some(Arc::new(key.under(envelope)));
                    }
                }
                Ok(plain)
            }
            (_, found) => {
                if let Some(envelope) = found {
                    let mut s = self.state.write().unwrap();
                    // Of the files met, unlock against the newest envelope,
                    // so a retired passphrase does not unlock a new machine
                    // just because an old file was read first.
                    let newer = s
                        .waiting
                        .as_ref()
                        .is_none_or(|w| w.key_id != envelope.key_id || envelope.rev >= w.rev);
                    if newer {
                        s.waiting = Some(envelope);
                    }
                }
                Err(StoreError::Locked)
            }
        }
    }

    /// The key this machine holds, to change what it is wrapped under.
    pub fn key(&self) -> Option<Arc<Key>> {
        self.state.read().unwrap().key.clone()
    }
}

/// A store whose contents are sealed. Everything else (health, capabilities,
/// versions and conditional writes) is the inner store's own.
pub struct Sealed {
    inner: Arc<dyn Store>,
    vault: Arc<Vault>,
}

impl Sealed {
    pub fn wrap(inner: Arc<dyn Store>, vault: Arc<Vault>) -> Arc<dyn Store> {
        Arc::new(Sealed { inner, vault })
    }
}

#[async_trait]
impl Store for Sealed {
    fn id(&self) -> &StoreId {
        self.inner.id()
    }
    fn kind(&self) -> StoreKind {
        self.inner.kind()
    }
    fn capabilities(&self) -> Capabilities {
        self.inner.capabilities()
    }
    async fn health(&self) -> Health {
        self.inner.health().await
    }
    async fn load(&self) -> Result<Option<Snapshot>, StoreError> {
        match self.inner.load().await? {
            Some(s) => Ok(Some(Snapshot {
                body: self.vault.open(&s.body)?,
                version: s.version,
            })),
            None => Ok(None),
        }
    }
    async fn save(&self, body: &[u8], expect: Expect) -> Result<Version, StoreError> {
        let sealed = self.vault.seal(body)?;
        self.inner.save(&sealed, expect).await
    }
    async fn versions(&self) -> Result<Vec<Saved>, StoreError> {
        self.inner.versions().await
    }
    /// Sealed copies open as usual; a plain one comes back as it is, for the
    /// caller that asked for exactly that.
    async fn load_untrusted(&self) -> Result<Option<Snapshot>, StoreError> {
        match self.inner.load().await? {
            Some(s) if is_sealed(&s.body) => Ok(Some(Snapshot {
                body: self.vault.open(&s.body)?,
                version: s.version,
            })),
            other => Ok(other),
        }
    }
    /// Opened like the current copy: with encryption on, an earlier copy
    /// that is not sealed is refused, whoever left it there.
    async fn load_version(&self, id: &str) -> Result<Option<Vec<u8>>, StoreError> {
        match self.inner.load_version(id).await? {
            Some(body) => Ok(Some(self.vault.open(&body)?)),
            None => Ok(None),
        }
    }
    fn shelf(&self, folder: &str) -> Option<Arc<dyn Shelf>> {
        let inner = self.inner.shelf(folder)?;
        Some(Arc::new(SealedShelf {
            inner,
            vault: self.vault.clone(),
        }))
    }
}

struct SealedShelf {
    inner: Arc<dyn Shelf>,
    vault: Arc<Vault>,
}

#[async_trait]
impl Shelf for SealedShelf {
    async fn names(&self) -> Result<Vec<String>, StoreError> {
        self.inner.names().await
    }
    fn slot(&self, name: &str) -> Option<Arc<dyn Store>> {
        Some(Sealed::wrap(self.inner.slot(name)?, self.vault.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cheap enough for tests; the real figure is [`Kdf::STANDARD`].
    const QUICK: Kdf = Kdf {
        memory_kib: 64,
        passes: 1,
        lanes: 1,
    };

    fn fresh() -> (Key, String) {
        create("correct horse battery", QUICK).unwrap()
    }

    #[test]
    fn sealed_data_opens_with_its_key_and_hides_what_it_holds() {
        let (key, _) = fresh();
        let plain = br#"{"accounts":[{"name":"Checking","total":473.97}]}"#;
        let sealed = key.seal(plain);
        assert!(is_sealed(&sealed));
        assert!(!sealed.windows(8).any(|w| w == b"Checking"));
        assert_eq!(key.open(&sealed).unwrap(), plain);
        // The same data sealed twice is never the same bytes.
        assert_ne!(key.seal(plain), sealed);
    }

    #[test]
    fn any_change_to_a_sealed_file_is_caught() {
        let (key, _) = fresh();
        let sealed = key.seal(b"{\"a\":1}");
        for at in [3, 12, sealed.len() / 2, sealed.len() - 1] {
            let mut bent = sealed.clone();
            bent[at] ^= 1;
            assert!(key.open(&bent).is_err(), "byte {at}");
        }
    }

    #[test]
    fn the_passphrase_or_the_recovery_code_opens_it_on_another_machine() {
        let (key, code) = fresh();
        let sealed = key.seal(b"ledger");
        let envelope = envelope_of(&sealed).unwrap();

        let by_pass = unlock_with_passphrase(&envelope, "correct horse battery").unwrap();
        assert_eq!(by_pass.open(&sealed).unwrap(), b"ledger");

        // Typed carelessly: lower case, no dashes, O for 0.
        let typed = code.replace('-', " ").to_lowercase().replace('0', "o");
        let by_code = unlock_with_recovery_code(&envelope, &typed).unwrap();
        assert_eq!(by_code.open(&sealed).unwrap(), b"ledger");

        assert_eq!(
            unlock_with_passphrase(&envelope, "wrong horse battery").unwrap_err(),
            SealError::WrongPassphrase
        );
        assert_eq!(
            unlock_with_recovery_code(&envelope, "AAAA-BBBB").unwrap_err(),
            SealError::WrongRecoveryCode
        );
    }

    #[test]
    fn a_kept_key_round_trips_through_the_keychain_form() {
        let (key, _) = fresh();
        let again = Key::import(&key.envelope, &key.export()).unwrap();
        let sealed = key.seal(b"x");
        assert_eq!(again.open(&sealed).unwrap(), b"x");
        assert!(Key::import(&key.envelope, "nothex").is_none());
    }

    #[test]
    fn a_new_passphrase_opens_what_the_old_one_did_and_the_old_one_stops() {
        let (key, code) = fresh();
        let before = key.seal(b"ledger");
        let changed = key.with_passphrase("a brand new passphrase").unwrap();
        assert_eq!(changed.id, key.id, "the same data key");
        assert_eq!(changed.envelope.rev, key.envelope.rev + 1);
        // What was sealed before still opens, and what is sealed now carries
        // the new envelope.
        assert_eq!(changed.open(&before).unwrap(), b"ledger");
        let after = changed.seal(b"ledger");
        let envelope = envelope_of(&after).unwrap();
        assert!(unlock_with_passphrase(&envelope, "correct horse battery").is_err());
        let opened = unlock_with_passphrase(&envelope, "a brand new passphrase").unwrap();
        assert_eq!(opened.open(&after).unwrap(), b"ledger");
        // The recovery code is untouched.
        assert!(unlock_with_recovery_code(&envelope, &code).is_ok());
        assert_eq!(
            key.with_passphrase("short").unwrap_err(),
            SealError::TooShort(PASSPHRASE_MIN)
        );
    }

    #[test]
    fn a_new_recovery_code_retires_the_old_one_and_keeps_the_passphrase() {
        let (key, old_code) = fresh();
        let (changed, new_code) = key.with_new_recovery_code();
        assert_ne!(new_code, old_code);
        let envelope = envelope_of(&changed.seal(b"x")).unwrap();
        assert!(unlock_with_recovery_code(&envelope, &old_code).is_err());
        assert!(unlock_with_recovery_code(&envelope, &new_code).is_ok());
        assert!(unlock_with_passphrase(&envelope, "correct horse battery").is_ok());
    }

    #[test]
    fn a_machine_takes_up_a_newer_envelope_it_meets_and_seals_with_it() {
        let (key, _) = fresh();
        let elsewhere = key.with_passphrase("a brand new passphrase").unwrap();
        let vault = Vault::new();
        vault.set(true, Some(key));
        // Still under the old envelope until it opens something newer.
        assert_eq!(vault.key().unwrap().envelope.rev, 0);
        vault
            .open(&elsewhere.seal(b"from the other machine"))
            .unwrap();
        assert_eq!(vault.key().unwrap().envelope.rev, 1);
        let written = vault.seal(b"mine").unwrap();
        let envelope = envelope_of(&written).unwrap();
        assert!(
            unlock_with_passphrase(&envelope, "correct horse battery").is_err(),
            "the retired passphrase is not written back"
        );
    }

    #[test]
    fn a_locked_machine_unlocks_against_the_newest_envelope_it_has_seen() {
        let (key, _) = fresh();
        let newer = key.with_passphrase("a brand new passphrase").unwrap();
        let vault = Vault::new();
        let _ = vault.open(&newer.seal(b"new"));
        let _ = vault.open(&key.seal(b"old, read second"));
        assert_eq!(vault.waiting().unwrap().rev, 1);
    }

    #[tokio::test]
    async fn an_earlier_copy_that_is_not_sealed_is_refused_once_encryption_is_on() {
        let dir = tempfile::tempdir().unwrap();
        let inner = Arc::new(crate::local::LocalStore::new(
            "l",
            dir.path().join("ledger.json"),
        ));
        inner.save(b"plain one", Expect::Absent).await.unwrap();
        let v = inner.load().await.unwrap().unwrap().version;
        inner.save(b"plain two", Expect::Version(v)).await.unwrap();
        let id = inner.versions().await.unwrap()[0].id.clone();

        let vault = Vault::new();
        let (key, _) = fresh();
        vault.set(true, Some(key));
        let sealed = Sealed::wrap(inner, vault);
        assert!(matches!(
            sealed.load_version(&id).await,
            Err(StoreError::Unsealed)
        ));
    }

    #[test]
    fn a_short_passphrase_is_refused() {
        assert_eq!(
            create("short", QUICK).unwrap_err(),
            SealError::TooShort(PASSPHRASE_MIN)
        );
    }

    #[test]
    fn recovery_codes_read_cleanly() {
        let (_, code) = fresh();
        assert_eq!(code.len(), 32 + 7, "{code}");
        assert!(
            code.chars()
                .all(|c| c == '-' || ALPHABET.contains(&(c as u8)))
        );
    }

    #[test]
    fn the_vault_never_writes_plain_once_encryption_is_on() {
        let vault = Vault::new();
        assert_eq!(vault.seal(b"x").unwrap(), b"x", "off: plain");
        vault.set(true, None);
        assert!(
            matches!(vault.seal(b"x"), Err(StoreError::Locked)),
            "on and locked: refused"
        );
        let (key, _) = fresh();
        vault.set(true, Some(key));
        let sealed = vault.seal(b"x").unwrap();
        assert!(is_sealed(&sealed));
        assert_eq!(vault.open(&sealed).unwrap(), b"x");
    }

    #[test]
    fn once_encryption_is_on_a_plain_copy_in_a_store_is_refused() {
        let plain = b"{\"plain\":true}";
        let vault = Vault::new();
        assert_eq!(vault.open(plain).unwrap(), plain, "off: read as it is");

        let (key, _) = fresh();
        vault.set(true, Some(key));
        assert!(matches!(vault.open(plain), Err(StoreError::Unsealed)));

        // Only while encryption is being turned on, and no longer after.
        {
            let _migrating = vault.migrating();
            assert_eq!(vault.open(plain).unwrap(), plain);
        }
        assert!(matches!(vault.open(plain), Err(StoreError::Unsealed)));

        // This machine's own files from before the key still read.
        assert_eq!(vault.open_local(plain).unwrap(), plain);
    }

    #[test]
    fn a_header_asking_for_an_absurd_cost_or_a_bad_salt_is_refused_not_obeyed() {
        let (key, _) = fresh();
        let good = key.envelope.clone();
        let costs = [
            Kdf {
                memory_kib: u32::MAX,
                ..QUICK
            },
            Kdf {
                passes: u32::MAX,
                ..QUICK
            },
            Kdf { passes: 0, ..QUICK },
            Kdf { lanes: 0, ..QUICK },
            Kdf {
                lanes: 1_000,
                ..QUICK
            },
            Kdf {
                memory_kib: 1,
                ..QUICK
            },
        ];
        for kdf in costs {
            let envelope = Envelope {
                kdf,
                ..good.clone()
            };
            assert_eq!(
                unlock_with_passphrase(&envelope, "correct horse battery").unwrap_err(),
                SealError::WrongPassphrase,
                "{kdf:?}"
            );
        }
        let mut short_salt = good.clone();
        short_salt.passphrase.salt = "ab".into();
        assert!(unlock_with_passphrase(&short_salt, "correct horse battery").is_err());
        // The real figure is inside the bounds.
        assert!(Kdf::STANDARD.params().is_some());
    }

    #[test]
    fn a_locked_read_remembers_what_to_unlock() {
        let (key, _) = fresh();
        let sealed = key.seal(b"x");
        let vault = Vault::new();
        assert!(matches!(vault.open(&sealed), Err(StoreError::Locked)));
        assert_eq!(vault.waiting().unwrap().key_id, key.id);
    }
}
