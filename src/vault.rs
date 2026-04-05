use std::fs;
use std::path::{Path, PathBuf};
use anyhow::{Context, Result};
use crate::session::Session;
use crate::obsidian::VAULT_NAME;

pub struct Vault {
    pub dir: PathBuf,
}

/// Result of mounting a target into a session directory.
pub struct MountInfo {
    /// Absolute path to the entry created inside the session directory.
    pub mount_path: PathBuf,
    /// Path relative to the vault root, for use in the obsidian:// URI `file=` parameter.
    /// e.g. "session-<uuid>/notes.md" or "session-<uuid>/mydir"
    pub vault_relative_path: String,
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

    /// Mounts the target directly into the session directory so Obsidian can index it.
    ///
    /// - **File**: hard-linked into the session dir (hard links appear as regular files;
    ///   Obsidian indexes them immediately). Falls back to copying if hard link fails (cross-device).
    /// - **Directory**: recursively mirrors the directory tree under `session/<basename>/`,
    ///   hard-linking every file. Obsidian indexes real files, not symlinks.
    ///
    /// Returns the vault-relative path for the obsidian:// URI.
    pub fn mount_target(&self, session: &Session, target: &Path) -> Result<MountInfo> {
        let session_name = format!("session-{}", session.id);

        let basename = target
            .file_name()
            .context("Target path has no file name component")?;

        if target.is_dir() {
            let dest = session.dir.join(basename);
            mirror_dir(target, &dest)
                .with_context(|| format!("Failed to mirror directory {}", target.display()))?;
            Ok(MountInfo {
                mount_path: dest,
                vault_relative_path: format!("{}/{}", session_name, basename.to_string_lossy()),
            })
        } else {
            let dest = session.dir.join(basename);
            hard_link_or_copy(target, &dest)
                .with_context(|| format!("Failed to link/copy file {}", target.display()))?;
            Ok(MountInfo {
                mount_path: dest,
                vault_relative_path: format!("{}/{}", session_name, basename.to_string_lossy()),
            })
        }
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
                    let _ = fs::remove_dir_all(&path);
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// Hard-links `src` to `dest`. Falls back to copying if the hard link fails (e.g. cross-device).
fn hard_link_or_copy(src: &Path, dest: &Path) -> Result<()> {
    if fs::hard_link(src, dest).is_err() {
        fs::copy(src, dest).with_context(|| {
            format!("Failed to copy {} → {}", src.display(), dest.display())
        })?;
    }
    Ok(())
}

/// Recursively mirrors `src_dir` into `dest_dir`, hard-linking (or copying) every file.
/// Subdirectories are created as real directories. Symlinks in the source are skipped.
fn mirror_dir(src_dir: &Path, dest_dir: &Path) -> Result<()> {
    fs::create_dir_all(dest_dir)?;
    for entry in fs::read_dir(src_dir)?.flatten() {
        let src_path = entry.path();
        let file_name = entry.file_name();
        let dest_path = dest_dir.join(&file_name);
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            mirror_dir(&src_path, &dest_path)?;
        } else if file_type.is_file() {
            hard_link_or_copy(&src_path, &dest_path)?;
        }
        // skip symlinks in source
    }
    Ok(())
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
        assert!(session.dir.exists());
    }

    #[test]
    fn test_create_session_writes_pid_file() {
        let (_tmp, vault) = make_vault();
        let session = vault.create_session().unwrap();
        assert!(session.pid_file().exists());
    }

    #[test]
    fn test_create_session_parallel_unique_dirs() {
        let (_tmp, vault) = make_vault();
        let s1 = vault.create_session().unwrap();
        let s2 = vault.create_session().unwrap();
        assert_ne!(s1.dir, s2.dir);
    }

    #[test]
    fn test_mount_target_file_creates_hard_link() {
        let (_tmp, vault) = make_vault();
        let session = vault.create_session().unwrap();

        let src_dir = TempDir::new().unwrap();
        let src_file = src_dir.path().join("notes.md");
        fs::write(&src_file, "# hello").unwrap();

        let info = vault.mount_target(&session, &src_file).unwrap();

        // mount_path is a real file (hard link), not a symlink
        let meta = fs::symlink_metadata(&info.mount_path).unwrap();
        assert!(!meta.file_type().is_symlink(), "should be a hard link, not a symlink");
        assert!(info.mount_path.is_file());

        // content is accessible
        assert_eq!(fs::read_to_string(&info.mount_path).unwrap(), "# hello");

        let session_name = format!("session-{}", session.id);
        assert_eq!(info.vault_relative_path, format!("{}/notes.md", session_name));
    }

    #[test]
    fn test_mount_target_file_edit_propagates_to_original() {
        let (_tmp, vault) = make_vault();
        let session = vault.create_session().unwrap();

        let src_dir = TempDir::new().unwrap();
        let src_file = src_dir.path().join("edit.md");
        fs::write(&src_file, "original").unwrap();

        let info = vault.mount_target(&session, &src_file).unwrap();
        fs::write(&info.mount_path, "edited").unwrap();

        // Edit via mount propagates back to original (shared inode)
        assert_eq!(fs::read_to_string(&src_file).unwrap(), "edited");
    }

    #[test]
    fn test_mount_target_directory_mirrors_files() {
        let (_tmp, vault) = make_vault();
        let session = vault.create_session().unwrap();

        let src_dir = TempDir::new().unwrap();
        let notes = src_dir.path().join("notes");
        fs::create_dir(&notes).unwrap();
        fs::write(notes.join("a.md"), "a").unwrap();
        fs::write(notes.join("b.md"), "b").unwrap();
        let sub = notes.join("sub");
        fs::create_dir(&sub).unwrap();
        fs::write(sub.join("c.md"), "c").unwrap();

        let info = vault.mount_target(&session, &notes).unwrap();

        assert!(info.mount_path.is_dir());
        // All files present as real files
        assert!(info.mount_path.join("a.md").is_file());
        assert!(info.mount_path.join("b.md").is_file());
        assert!(info.mount_path.join("sub/c.md").is_file());
        // None are symlinks
        assert!(!fs::symlink_metadata(info.mount_path.join("a.md")).unwrap().file_type().is_symlink());

        let session_name = format!("session-{}", session.id);
        assert_eq!(info.vault_relative_path, format!("{}/notes", session_name));
    }

    #[test]
    fn test_cleanup_session_removes_dir() {
        let (_tmp, vault) = make_vault();
        let session = vault.create_session().unwrap();
        vault.cleanup_session(&session).unwrap();
        assert!(!session.dir.exists());
    }

    #[test]
    fn test_cleanup_orphaned_sessions_removes_dead_pid() {
        let (_tmp, vault) = make_vault();
        let session = vault.create_session().unwrap();
        fs::write(session.pid_file(), "99999999").unwrap();
        vault.cleanup_orphaned_sessions().unwrap();
        assert!(!session.dir.exists());
    }

    #[test]
    fn test_cleanup_orphaned_sessions_leaves_live_pid() {
        let (_tmp, vault) = make_vault();
        let session = vault.create_session().unwrap();
        vault.cleanup_orphaned_sessions().unwrap();
        assert!(session.dir.exists());
    }

    #[test]
    fn test_cleanup_orphaned_sessions_removes_no_pid_file() {
        let (_tmp, vault) = make_vault();
        let orphan = vault.dir.join("session-orphan-nopid");
        fs::create_dir_all(&orphan).unwrap();
        vault.cleanup_orphaned_sessions().unwrap();
        assert!(!orphan.exists());
    }
}
