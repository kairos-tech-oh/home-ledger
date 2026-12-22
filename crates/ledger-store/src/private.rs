//! Files and folders only this machine's user can read.
//!
//! With encryption off, which is the default, a ledger on this computer is
//! protected only by the operating system's permissions. Files written with
//! the process's default mode are commonly readable by every account on a
//! Linux or macOS machine, so everything the app keeps for itself is created
//! owner-only instead: the ledger in a "this computer" store, the outbox, the
//! local history, snapshots and bank connections, and `config.json`.
//!
//! The mode is given when the file is created, never added afterwards, so
//! there is no moment when the content is readable by others. On Windows a
//! file inherits its folder's access list, and the app's folders are inside
//! the user's own profile, so nothing is done there.

use std::io;
use std::path::Path;

#[cfg(unix)]
const FILE_MODE: u32 = 0o600;
#[cfg(unix)]
const DIR_MODE: u32 = 0o700;

/// Writes `bytes` to `path`, which only this user can read. Meant for a
/// temporary file that is then renamed into place: the rename keeps its mode.
pub async fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use tokio::io::AsyncWriteExt;
    let mut options = tokio::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    options.mode(FILE_MODE);
    let mut file = options.open(path).await?;
    // A leftover file from an earlier run keeps the mode it was made with;
    // tighten it before anything is written into it.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(FILE_MODE))
            .await?;
    }
    file.write_all(bytes).await?;
    file.flush().await
}

/// The same, for code that is not async.
pub fn write_sync(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(FILE_MODE);
    }
    let mut file = options.open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(FILE_MODE))?;
    }
    file.write_all(bytes)
}

/// Creates the app's own folder, and any above it that are missing, so only
/// this user can open it, and tightens it if it is already there. Only for
/// folders the app owns outright, never one the person chose for a store.
pub fn own_dir(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(DIR_MODE)
            .create(dir)?;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(DIR_MODE))
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(dir)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn mode(path: &Path) -> u32 {
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[tokio::test]
    async fn a_file_written_here_is_readable_by_its_owner_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ledger.json");
        write(&path, b"{}").await.unwrap();
        assert_eq!(mode(&path), 0o600);

        let other = dir.path().join("config.json");
        // Left over from before, readable by everyone: tightened on rewrite.
        std::fs::write(&other, b"old").unwrap();
        std::fs::set_permissions(&other, std::fs::Permissions::from_mode(0o644)).unwrap();
        write_sync(&other, b"new").unwrap();
        assert_eq!(mode(&other), 0o600);
        assert_eq!(std::fs::read(&other).unwrap(), b"new");
    }

    #[test]
    fn the_apps_own_folder_is_closed_to_other_accounts() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("home-ledger").join("data");
        own_dir(&data).unwrap();
        assert_eq!(mode(&data), 0o700);
        std::fs::set_permissions(&data, std::fs::Permissions::from_mode(0o755)).unwrap();
        own_dir(&data).unwrap();
        assert_eq!(mode(&data), 0o700, "an existing one is tightened");
    }
}
