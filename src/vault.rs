use std::fs;
use std::path::{Path, PathBuf};
use anyhow::{Context, Result};
use crate::session::Session;
use crate::obsidian::VAULT_NAME;

pub struct Vault {
    pub dir: PathBuf,
}

impl Vault {
    /// Opens (and creates if needed) the managed vault at ~/.vaultless-obsidian/<VAULT_NAME>/.
    pub fn open() -> Result<Self> {
        let home = std::env::var("HOME").context("HOME environment variable not set")?;
        let dir = PathBuf::from(home)
            .join(".vaultless-obsidian")
            .join(VAULT_NAME);
        fs::create_dir_all(&dir)
            .with_context(|| format!("Failed to create vault directory: {}", dir.display()))?;
        Ok(Vault { dir })
    }

    /// Opens a Vault rooted at an arbitrary directory (used in tests).
    pub fn open_at(dir: PathBuf) -> Result<Self> {
        fs::create_dir_all(&dir)
            .with_context(|| format!("Failed to create vault directory: {}", dir.display()))?;
        Ok(Vault { dir })
    }

    /// Creates a session subdirectory and writes the current PID into it.
    pub fn create_session(&self) -> Result<Session> {
        let session = Session::new(&self.dir);
        fs::create_dir_all(&session.dir)
            .with_context(|| format!("Failed to create session dir: {}", session.dir.display()))?;
        session.write_pid()?;
        Ok(session)
    }

    /// Creates a symlink `<session.dir>/<target.file_name()>` → `target`.
    /// Returns the symlink path.
    pub fn symlink_target(&self, session: &Session, target: &Path) -> Result<PathBuf> {
        let basename = target
            .file_name()
            .context("Target path has no file name component")?;
        let link_path = session.dir.join(basename);
        std::os::unix::fs::symlink(target, &link_path).with_context(|| {
            format!(
                "Failed to create symlink {} → {}",
                link_path.display(),
                target.display()
            )
        })?;
        Ok(link_path)
    }

    /// Removes a session directory and all its contents.
    pub fn cleanup_session(&self, session: &Session) -> Result<()> {
        fs::remove_dir_all(&session.dir).with_context(|| {
            format!("Failed to remove session dir: {}", session.dir.display())
        })?;
        Ok(())
    }

    /// Scans the vault for session dirs whose PID is no longer alive and removes them.
    pub fn cleanup_orphaned_sessions(&self) -> Result<()> {
        let entries = fs::read_dir(&self.dir)
            .with_context(|| format!("Failed to read vault dir: {}", self.dir.display()))?;
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if !name.starts_with("session-") {
                continue;
            }
            match Session::read_pid(&path) {
                Some(pid) if !Session::is_pid_alive(pid) => {
                    let _ = fs::remove_dir_all(&path);
                }
                None => {
                    // No PID file — orphaned, remove it
                    let _ = fs::remove_dir_all(&path);
                }
                _ => {} // PID is alive, leave it
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn make_vault() -> (TempDir, Vault) {
        let tmp = TempDir::new().unwrap();
        let vault = Vault::open_at(tmp.path().to_path_buf()).unwrap();
        (tmp, vault)
    }

    #[test]
    fn test_create_session_creates_dir() {
        let (_tmp, vault) = make_vault();
        let session = vault.create_session().unwrap();
        assert!(session.dir.exists(), "session dir should exist");
    }

    #[test]
    fn test_create_session_writes_pid_file() {
        let (_tmp, vault) = make_vault();
        let session = vault.create_session().unwrap();
        assert!(session.pid_file().exists(), ".pid file should exist");
    }

    #[test]
    fn test_create_session_parallel_unique_dirs() {
        let (_tmp, vault) = make_vault();
        let s1 = vault.create_session().unwrap();
        let s2 = vault.create_session().unwrap();
        assert_ne!(s1.dir, s2.dir);
    }

    #[test]
    fn test_symlink_target_file() {
        let (_tmp, vault) = make_vault();
        let session = vault.create_session().unwrap();

        let target_dir = TempDir::new().unwrap();
        let target_file = target_dir.path().join("notes.md");
        std::fs::write(&target_file, "# hello").unwrap();

        let link = vault.symlink_target(&session, &target_file).unwrap();
        assert!(link.exists(), "symlink should resolve to existing file");
        assert_eq!(link.file_name().unwrap(), "notes.md");

        let meta = std::fs::symlink_metadata(&link).unwrap();
        assert!(meta.file_type().is_symlink());
    }

    #[test]
    fn test_symlink_target_directory() {
        let (_tmp, vault) = make_vault();
        let session = vault.create_session().unwrap();

        let target_dir = TempDir::new().unwrap();
        let sub = target_dir.path().join("mydir");
        std::fs::create_dir(&sub).unwrap();

        let link = vault.symlink_target(&session, &sub).unwrap();
        assert!(link.exists());

        let meta = std::fs::symlink_metadata(&link).unwrap();
        assert!(meta.file_type().is_symlink());
    }

    #[test]
    fn test_cleanup_session_removes_dir() {
        let (_tmp, vault) = make_vault();
        let session = vault.create_session().unwrap();
        assert!(session.dir.exists());

        vault.cleanup_session(&session).unwrap();
        assert!(!session.dir.exists(), "session dir should be gone after cleanup");
    }

    #[test]
    fn test_cleanup_orphaned_sessions_removes_dead_pid() {
        let (_tmp, vault) = make_vault();
        let session = vault.create_session().unwrap();

        // Overwrite .pid with a dead PID
        std::fs::write(session.pid_file(), "99999999").unwrap();

        vault.cleanup_orphaned_sessions().unwrap();
        assert!(!session.dir.exists(), "orphaned session should be removed");
    }

    #[test]
    fn test_cleanup_orphaned_sessions_leaves_live_pid() {
        let (_tmp, vault) = make_vault();
        let session = vault.create_session().unwrap();
        // .pid already contains current PID (written by create_session)

        vault.cleanup_orphaned_sessions().unwrap();
        assert!(session.dir.exists(), "live session should NOT be removed");
    }

    #[test]
    fn test_cleanup_orphaned_sessions_removes_no_pid_file() {
        let (_tmp, vault) = make_vault();
        // Manually create a session dir with no .pid file
        let orphan = vault.dir.join("session-orphan-nopid");
        std::fs::create_dir_all(&orphan).unwrap();

        vault.cleanup_orphaned_sessions().unwrap();
        assert!(!orphan.exists(), "session with no .pid should be removed");
    }
}
