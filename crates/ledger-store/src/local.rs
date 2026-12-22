//! A ledger in a file on this machine. Also the shape a NAS mount takes,
//! which is why the guarantees it reports are configurable.

use crate::store::*;
use async_trait::async_trait;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::Mutex;

pub struct LocalStore {
    id: StoreId,
    path: PathBuf,
    kind: StoreKind,
    capabilities: Capabilities,
    /// Whether a missing directory may be created. False for a mounted share:
    /// creating the mount point would write to the local disk underneath it
    /// and look like a successful save that never reached the NAS.
    create_dirs: bool,
    anchor: Option<PathBuf>,
    /// Serialises this process's own writes. Cross-process safety comes from
    /// the atomic rename, not from this.
    gate: Arc<Mutex<()>>,
    /// Keep the last [`VERSIONS_KEPT`] saves beside the file, to put one back.
    /// Only the ledger in a store on this computer: a share is someone else's
    /// folder, and a machine's own history object needs none.
    keep_versions: bool,
}

/// How many earlier saves a store on this computer keeps.
pub const VERSIONS_KEPT: usize = 20;
/// The folder beside the ledger they are kept in.
const VERSIONS_DIR: &str = ".versions";

impl LocalStore {
    /// A file only this app writes.
    pub fn new(id: impl Into<String>, path: impl Into<PathBuf>) -> Self {
        Self {
            id: StoreId(id.into()),
            path: path.into(),
            kind: StoreKind::Local,
            capabilities: Capabilities {
                cas: Cas::LocalLock,
                shared: false,
                max_bytes: 64 * 1024 * 1024,
            },
            create_dirs: true,
            anchor: None,
            gate: Arc::new(Mutex::new(())),
            keep_versions: true,
        }
    }

    /// A file on a mounted share. Locking over SMB/NFS is not dependable, so
    /// this says so rather than pretending otherwise.
    pub fn nas(id: impl Into<String>, path: impl Into<PathBuf>) -> Self {
        let mut store = Self::new(id, path);
        store.kind = StoreKind::Nas;
        store.capabilities = Capabilities {
            cas: Cas::BestEffort,
            shared: true,
            max_bytes: 64 * 1024 * 1024,
        };
        store.create_dirs = false;
        store.keep_versions = false;
        store
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Where earlier saves of this file are kept: `.versions/<file stem>/`.
    fn versions_dir(&self) -> Option<PathBuf> {
        let stem = self.path.file_stem()?.to_str()?;
        Some(self.path.parent()?.join(VERSIONS_DIR).join(stem))
    }

    /// A kept save's name: the millisecond it was replaced, `.json`. Anything
    /// else is not one, so an id from outside can never name another file.
    fn version_millis(name: &str) -> Option<i64> {
        let digits = name.strip_suffix(".json")?;
        (!digits.is_empty() && digits.len() <= 16 && digits.bytes().all(|b| b.is_ascii_digit()))
            .then(|| digits.parse().ok())
            .flatten()
    }

    /// Removes every kept copy that is not sealed. Run when encryption is on,
    /// so turning it on leaves nothing readable behind.
    async fn drop_plain_versions(&self) {
        let Some(dir) = self.versions_dir() else {
            return;
        };
        let Ok(mut entries) = tokio::fs::read_dir(&dir).await else {
            return;
        };
        while let Ok(Some(entry)) = entries.next_entry().await {
            let path = entry.path();
            let named = entry
                .file_name()
                .to_str()
                .is_some_and(|n| Self::version_millis(n).is_some());
            if !named {
                continue;
            }
            let plain = match tokio::fs::read(&path).await {
                Ok(bytes) => !crate::sealed::is_sealed(&bytes),
                Err(_) => false,
            };
            if plain && let Err(e) = tokio::fs::remove_file(&path).await {
                tracing::warn!(error = %e, "a readable earlier copy could not be removed");
            }
        }
    }

    /// Keeps the copy about to be replaced, then drops all but the newest
    /// [`VERSIONS_KEPT`]. Best effort: failing to keep a copy is logged, and
    /// never stops the save it was made for.
    async fn keep_version(&self, previous: &[u8]) {
        let Some(dir) = self.versions_dir() else {
            return;
        };
        let kept = async {
            tokio::fs::create_dir_all(&dir).await?;
            let mut millis = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as i64;
            while tokio::fs::try_exists(dir.join(format!("{millis}.json"))).await? {
                millis += 1;
            }
            crate::private::write(&dir.join(format!("{millis}.json")), previous).await?;
            let mut names = Vec::new();
            let mut entries = tokio::fs::read_dir(&dir).await?;
            while let Some(entry) = entries.next_entry().await? {
                if let Some(m) = entry.file_name().to_str().and_then(Self::version_millis) {
                    names.push(m);
                }
            }
            names.sort_unstable_by_key(|m| std::cmp::Reverse(*m));
            for old in names.into_iter().skip(VERSIONS_KEPT) {
                let _ = tokio::fs::remove_file(dir.join(format!("{old}.json"))).await;
            }
            Ok::<(), std::io::Error>(())
        };
        if let Err(e) = kept.await {
            tracing::warn!(error = %e, "an earlier copy of the ledger could not be kept");
        }
    }

    /// The version of a body is its content hash, so a file edited outside
    /// this app still compares unequal and is caught as a conflict.
    fn version_of(body: &[u8]) -> Version {
        let mut hasher = DefaultHasher::new();
        body.hash(&mut hasher);
        Version(format!("{:016x}", hasher.finish()))
    }

    async fn read_raw(&self) -> Result<Option<Vec<u8>>, StoreError> {
        match tokio::fs::read(&self.path).await {
            Ok(bytes) => Ok(Some(bytes)),
            // A missing file in a directory that exists is a first run. A
            // missing directory is a store we cannot reach — an unmounted
            // share looks exactly like an empty one otherwise, and adopting
            // "empty" would propose wiping the ledger.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if self.dir_exists().await {
                    Ok(None)
                } else {
                    Err(StoreError::Unreachable(format!(
                        "{} is not there",
                        self.path.parent().unwrap_or(&self.path).display()
                    )))
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                Err(StoreError::Denied(e.to_string()))
            }
            Err(e) => Err(StoreError::Unreachable(e.to_string())),
        }
    }

    fn slot_in(&self, dir: &Path, name: &str) -> Self {
        Self {
            id: StoreId(format!("{}/{name}", self.id)),
            path: dir.join(format!("{name}.json")),
            kind: self.kind,
            capabilities: self.capabilities,
            create_dirs: self.create_dirs,
            anchor: self.path.parent().map(Path::to_path_buf),
            gate: self.gate.clone(),
            keep_versions: false,
        }
    }

    async fn prepare_dir(&self) -> Result<(), StoreError> {
        let Some(dir) = self.path.parent() else {
            return Ok(());
        };
        let present = tokio::fs::metadata(dir)
            .await
            .map(|m| m.is_dir())
            .unwrap_or(false);
        if present {
            return Ok(());
        }
        if !self.create_dirs && (self.anchor.is_none() || !self.dir_exists().await) {
            return Err(StoreError::Unreachable(format!(
                "{} is not mounted",
                dir.display()
            )));
        }
        tokio::fs::create_dir_all(dir).await?;
        Ok(())
    }

    async fn lock_file(&self) -> Result<Option<std::fs::File>, StoreError> {
        let mut name = self.path.as_os_str().to_owned();
        name.push(".lock");
        let path = PathBuf::from(name);
        let locked = tokio::task::spawn_blocking(move || {
            let file = std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(&path)?;
            file.lock()?;
            Ok::<_, std::io::Error>(file)
        })
        .await
        .map_err(|e| StoreError::Unreachable(e.to_string()))?;
        match locked {
            Ok(file) => Ok(Some(file)),
            Err(_) if self.capabilities.cas == Cas::BestEffort => Ok(None),
            Err(e) => Err(StoreError::Io(e)),
        }
    }

    async fn dir_exists(&self) -> bool {
        match self.anchor.as_deref().or(self.path.parent()) {
            Some(dir) => tokio::fs::metadata(dir)
                .await
                .map(|m| m.is_dir())
                .unwrap_or(false),
            None => false,
        }
    }
}

#[async_trait]
impl Store for LocalStore {
    fn id(&self) -> &StoreId {
        &self.id
    }

    fn kind(&self) -> StoreKind {
        self.kind
    }

    fn capabilities(&self) -> Capabilities {
        self.capabilities
    }

    async fn health(&self) -> Health {
        // The directory has to exist and be writable; the file itself need not.
        let dir = match self.path.parent() {
            Some(d) => d,
            None => return Health::Unreachable("path has no parent".into()),
        };
        match tokio::fs::metadata(dir).await {
            Ok(meta) if meta.is_dir() => {
                if meta.permissions().readonly() {
                    Health::Denied(format!("{} is read only", dir.display()))
                } else {
                    Health::Reachable
                }
            }
            Ok(_) => Health::Unreachable(format!("{} is not a directory", dir.display())),
            Err(e) => Health::Unreachable(e.to_string()),
        }
    }

    async fn load(&self) -> Result<Option<Snapshot>, StoreError> {
        Ok(self.read_raw().await?.map(|body| Snapshot {
            version: Self::version_of(&body),
            body,
        }))
    }

    async fn save(&self, body: &[u8], expect: Expect) -> Result<Version, StoreError> {
        let limit = self.capabilities.max_bytes;
        if body.len() as u64 > limit {
            return Err(StoreError::TooLarge {
                size: body.len() as u64,
                limit,
            });
        }

        let _held = self.gate.lock().await;
        self.prepare_dir().await?;
        let _locked = self.lock_file().await?;

        let current = self.read_raw().await?;
        match (&expect, &current) {
            (Expect::Absent, Some(_)) => return Err(StoreError::Conflict),
            (Expect::Version(_), None) => return Err(StoreError::Conflict),
            (Expect::Version(want), Some(bytes)) if &Self::version_of(bytes) != want => {
                return Err(StoreError::Conflict);
            }
            _ => {}
        }

        if self.keep_versions {
            // Once what is saved is encrypted, no readable copy is kept: not
            // the one being replaced, and not any kept from before.
            let sealing = crate::sealed::is_sealed(body);
            if sealing {
                self.drop_plain_versions().await;
            }
            if let Some(previous) = &current
                && (!sealing || crate::sealed::is_sealed(previous))
            {
                self.keep_version(previous).await;
            }
        }

        // Write beside the target and rename: a crash mid-write leaves the
        // previous document intact rather than a truncated one.
        let temp = self
            .path
            .with_extension(format!("tmp-{}", uuid::Uuid::new_v4().simple()));
        // A file on this computer is the app's own and only this user's to
        // read. A share is written as before: it may rely on others reading it.
        if self.kind == StoreKind::Local {
            crate::private::write(&temp, body).await?;
        } else {
            tokio::fs::write(&temp, body).await?;
        }
        if let Err(e) = tokio::fs::rename(&temp, &self.path).await {
            let _ = tokio::fs::remove_file(&temp).await;
            return Err(StoreError::Io(e));
        }

        Ok(Self::version_of(body))
    }

    async fn versions(&self) -> Result<Vec<Saved>, StoreError> {
        let Some(dir) = self.versions_dir().filter(|_| self.keep_versions) else {
            return Ok(Vec::new());
        };
        let mut found = Vec::new();
        let mut entries = match tokio::fs::read_dir(&dir).await {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(StoreError::Io(e)),
        };
        while let Some(entry) = entries.next_entry().await? {
            let Some(name) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            let Some(millis) = Self::version_millis(&name) else {
                continue;
            };
            let size = entry.metadata().await.map(|m| m.len()).unwrap_or(0);
            found.push((millis, name, size));
        }
        found.sort_unstable_by_key(|v| std::cmp::Reverse(v.0));
        Ok(found
            .into_iter()
            .map(|(millis, id, size)| Saved {
                id,
                saved_at: iso_from_unix(millis.div_euclid(1000)),
                size,
                current: false,
            })
            .collect())
    }

    async fn load_version(&self, id: &str) -> Result<Option<Vec<u8>>, StoreError> {
        if Self::version_millis(id).is_none() {
            return Ok(None);
        }
        let Some(dir) = self.versions_dir().filter(|_| self.keep_versions) else {
            return Ok(None);
        };
        match tokio::fs::read(dir.join(id)).await {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(StoreError::Io(e)),
        }
    }

    fn shelf(&self, folder: &str) -> Option<Arc<dyn Shelf>> {
        if !shelf_name_ok(folder) || self.anchor.is_some() {
            return None;
        }
        let owner = self.path.parent()?.to_path_buf();
        Some(Arc::new(LocalShelf {
            dir: owner.join(folder),
            owner,
            template: Self {
                id: self.id.clone(),
                path: self.path.clone(),
                kind: self.kind,
                capabilities: self.capabilities,
                create_dirs: self.create_dirs,
                anchor: None,
                gate: self.gate.clone(),
                keep_versions: false,
            },
        }))
    }
}

struct LocalShelf {
    dir: PathBuf,
    owner: PathBuf,
    template: LocalStore,
}

#[async_trait]
impl Shelf for LocalShelf {
    async fn names(&self) -> Result<Vec<String>, StoreError> {
        let mut entries = match tokio::fs::read_dir(&self.dir).await {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return if tokio::fs::metadata(&self.owner).await.is_ok() {
                    Ok(Vec::new())
                } else {
                    Err(StoreError::Unreachable(format!(
                        "{} is not there",
                        self.owner.display()
                    )))
                };
            }
            Err(e) => return Err(StoreError::Unreachable(e.to_string())),
        };
        let mut names = Vec::new();
        while let Some(entry) = entries.next_entry().await? {
            let file = entry.file_name();
            if let Some(name) = file.to_str().and_then(|f| f.strip_suffix(".json"))
                && shelf_name_ok(name)
            {
                names.push(name.to_string());
            }
        }
        names.sort();
        Ok(names)
    }

    fn slot(&self, name: &str) -> Option<Arc<dyn Store>> {
        shelf_name_ok(name)
            .then(|| Arc::new(self.template.slot_in(&self.dir, name)) as Arc<dyn Store>)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(dir: &tempfile::TempDir) -> LocalStore {
        LocalStore::new("local", dir.path().join("ledger.json"))
    }

    async fn save_all(s: &dyn Store, bodies: &[&[u8]]) {
        for body in bodies {
            let expect = match s.load().await.unwrap() {
                Some(found) => Expect::Version(found.version),
                None => Expect::Absent,
            };
            s.save(body, expect).await.unwrap();
        }
    }

    #[tokio::test]
    async fn each_save_keeps_the_copy_it_replaces_newest_first() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(&dir);
        save_all(&s, &[b"one", b"two", b"three"]).await;
        let kept = s.versions().await.unwrap();
        assert_eq!(kept.len(), 2, "the first save replaced nothing");
        assert!(kept.iter().all(|v| !v.current));
        let bodies: Vec<Vec<u8>> = {
            let mut out = Vec::new();
            for v in &kept {
                out.push(s.load_version(&v.id).await.unwrap().unwrap());
            }
            out
        };
        assert_eq!(bodies, [b"two".to_vec(), b"one".to_vec()]);
        assert_eq!(kept[0].size, 3);
        assert!(kept[0].saved_at.ends_with('Z'));
    }

    #[tokio::test]
    async fn only_the_last_twenty_saves_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(&dir);
        let bodies: Vec<Vec<u8>> = (0..25).map(|n| format!("save {n}").into_bytes()).collect();
        let refs: Vec<&[u8]> = bodies.iter().map(Vec::as_slice).collect();
        save_all(&s, &refs).await;
        let kept = s.versions().await.unwrap();
        assert_eq!(kept.len(), VERSIONS_KEPT);
        let newest = s.load_version(&kept[0].id).await.unwrap().unwrap();
        assert_eq!(newest, b"save 23", "the one replaced by the last save");
    }

    #[tokio::test]
    async fn a_version_id_cannot_name_any_other_file() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(&dir);
        save_all(&s, &[b"one", b"two"]).await;
        std::fs::write(dir.path().join("secret.json"), b"not a version").unwrap();
        for id in [
            "../../secret.json",
            "../ledger.json",
            "secret.json",
            "",
            "123",
            "12a.json",
            "/etc/passwd",
        ] {
            assert_eq!(s.load_version(id).await.unwrap(), None, "{id}");
        }
    }

    #[tokio::test]
    async fn once_saves_are_encrypted_no_readable_copy_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(&dir);
        save_all(&s, &[b"plain one", b"plain two"]).await;
        assert_eq!(s.versions().await.unwrap().len(), 1);
        let mut first: Vec<u8> = crate::sealed::MAGIC.to_vec();
        first.extend_from_slice(b"sealed one");
        let mut second: Vec<u8> = crate::sealed::MAGIC.to_vec();
        second.extend_from_slice(b"sealed two");
        save_all(&s, &[&first, &second]).await;
        let kept = s.versions().await.unwrap();
        assert_eq!(kept.len(), 1, "only the sealed copy, never a plain one");
        let body = s.load_version(&kept[0].id).await.unwrap().unwrap();
        assert!(crate::sealed::is_sealed(&body));
    }

    #[tokio::test]
    async fn a_share_and_a_machines_own_objects_keep_no_copies() {
        let dir = tempfile::tempdir().unwrap();
        let share = LocalStore::nas("nas", dir.path().join("ledger.json"));
        save_all(&share, &[b"one", b"two"]).await;
        assert!(share.versions().await.unwrap().is_empty());
        assert!(!dir.path().join(".versions").exists());

        let s = store(&dir);
        let slot = s.shelf("history").unwrap().slot("abc").unwrap();
        save_all(slot.as_ref(), &[b"[]", b"[1]"]).await;
        assert!(slot.versions().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn an_empty_store_loads_as_nothing() {
        let dir = tempfile::tempdir().unwrap();
        assert!(store(&dir).load().await.unwrap().is_none());
    }

    #[tokio::test]
    async fn a_document_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(&dir);
        let version = s.save(b"{\"v\":3}", Expect::Absent).await.unwrap();

        let got = s.load().await.unwrap().expect("something stored");
        assert_eq!(got.body, b"{\"v\":3}");
        assert_eq!(got.version, version);
    }

    #[tokio::test]
    async fn creating_twice_conflicts() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(&dir);
        s.save(b"first", Expect::Absent).await.unwrap();

        let again = s.save(b"second", Expect::Absent).await;
        assert!(matches!(again, Err(StoreError::Conflict)));
        // The first write survived, which is the whole point.
        assert_eq!(s.load().await.unwrap().unwrap().body, b"first");
    }

    #[tokio::test]
    async fn a_stale_version_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(&dir);
        let first = s.save(b"one", Expect::Absent).await.unwrap();
        s.save(b"two", Expect::Version(first.clone()))
            .await
            .unwrap();

        // Someone still holding the first version must not win.
        let stale = s.save(b"three", Expect::Version(first)).await;
        assert!(matches!(stale, Err(StoreError::Conflict)));
        assert_eq!(s.load().await.unwrap().unwrap().body, b"two");
    }

    #[tokio::test]
    async fn a_file_changed_outside_the_app_is_caught() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(&dir);
        let version = s.save(b"ours", Expect::Absent).await.unwrap();

        std::fs::write(s.path(), b"edited by hand").unwrap();

        let write = s.save(b"ours again", Expect::Version(version)).await;
        assert!(matches!(write, Err(StoreError::Conflict)));
    }

    #[tokio::test]
    async fn force_overwrites_whatever_is_there() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(&dir);
        s.save(b"one", Expect::Absent).await.unwrap();
        s.save(b"forced", Expect::Force).await.unwrap();
        assert_eq!(s.load().await.unwrap().unwrap().body, b"forced");
    }

    #[tokio::test]
    async fn an_oversized_document_is_refused_before_it_is_written() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = store(&dir);
        s.capabilities.max_bytes = 8;

        let write = s.save(b"far too long to fit", Expect::Absent).await;
        assert!(matches!(write, Err(StoreError::TooLarge { .. })));
        assert!(s.load().await.unwrap().is_none());
    }

    #[tokio::test]
    async fn a_nas_store_admits_it_cannot_lock() {
        let dir = tempfile::tempdir().unwrap();
        let s = LocalStore::nas("nas", dir.path().join("ledger.json"));
        assert_eq!(s.capabilities().cas, Cas::BestEffort);
        assert!(s.capabilities().shared);
    }

    #[tokio::test]
    async fn health_reports_a_missing_directory() {
        let s = LocalStore::new("gone", "/definitely/not/here/ledger.json");
        assert!(!s.health().await.is_reachable());
    }

    #[tokio::test]
    async fn a_missing_directory_is_unreachable_not_empty() {
        // The distinction that matters: an unmounted share must not read as an
        // empty ledger, or the app would offer to start one from scratch.
        let s = LocalStore::new("gone", "/definitely/not/here/ledger.json");
        let read = s.load().await;
        assert!(matches!(read, Err(StoreError::Unreachable(_))));
    }

    #[tokio::test]
    async fn a_missing_file_in_a_real_directory_is_just_a_first_run() {
        let dir = tempfile::tempdir().unwrap();
        assert!(store(&dir).load().await.unwrap().is_none());
    }

    #[tokio::test]
    async fn an_unmounted_share_refuses_the_write_rather_than_faking_it() {
        // Writing here would create the mount point on the local disk and
        // report success, with the data nowhere near the NAS.
        let s = LocalStore::nas("nas", "/definitely/not/mounted/ledger.json");
        let write = s.save(b"{}", Expect::Absent).await;
        assert!(matches!(write, Err(StoreError::Unreachable(_))));
        assert!(!std::path::Path::new("/definitely/not/mounted").exists());
    }

    #[tokio::test]
    async fn a_shelf_lists_what_its_slots_hold() {
        let dir = tempfile::tempdir().unwrap();
        let shelf = store(&dir).shelf("history").unwrap();
        assert!(shelf.names().await.unwrap().is_empty());

        let slot = shelf.slot("abc-1").unwrap();
        assert!(slot.load().await.unwrap().is_none());
        slot.save(b"[]", Expect::Absent).await.unwrap();
        std::fs::write(dir.path().join("history/not ok.json"), b"[]").unwrap();

        assert_eq!(shelf.names().await.unwrap(), vec!["abc-1"]);
        assert!(shelf.slot("../ledger").is_none());
    }

    #[tokio::test]
    async fn a_shelf_on_a_missing_directory_is_unreachable() {
        let s = LocalStore::new("gone", "/definitely/not/here/ledger.json");
        let shelf = s.shelf("history").unwrap();
        assert!(matches!(
            shelf.names().await,
            Err(StoreError::Unreachable(_))
        ));
        let slot = shelf.slot("abc").unwrap();
        assert!(matches!(slot.load().await, Err(StoreError::Unreachable(_))));
    }

    #[tokio::test]
    async fn a_shelf_on_a_mounted_share_may_create_its_folder() {
        let dir = tempfile::tempdir().unwrap();
        let share = LocalStore::nas("nas", dir.path().join("ledger.json"));
        let slot = share.shelf("history").unwrap().slot("abc").unwrap();
        slot.save(b"[]", Expect::Absent).await.unwrap();
        assert!(dir.path().join("history/abc.json").exists());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn two_instances_creating_at_once_have_one_winner() {
        for _ in 0..50 {
            let dir = tempfile::tempdir().unwrap();
            let one = store(&dir);
            let two = store(&dir);
            let (a, b) = tokio::join!(
                one.save(b"one", Expect::Absent),
                two.save(b"two", Expect::Absent)
            );
            let wins = [a.is_ok(), b.is_ok()].iter().filter(|w| **w).count();
            assert_eq!(wins, 1);
            assert!(
                matches!(a, Err(StoreError::Conflict)) || matches!(b, Err(StoreError::Conflict))
            );
        }
    }

    #[tokio::test]
    async fn a_lock_file_is_not_listed_on_the_shelf() {
        let dir = tempfile::tempdir().unwrap();
        let shelf = store(&dir).shelf("history").unwrap();
        shelf
            .slot("abc")
            .unwrap()
            .save(b"[]", Expect::Absent)
            .await
            .unwrap();
        assert!(dir.path().join("history/abc.json.lock").exists());
        assert_eq!(shelf.names().await.unwrap(), vec!["abc"]);
    }
}
