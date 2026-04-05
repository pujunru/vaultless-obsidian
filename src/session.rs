use std::path::{Path, PathBuf};
use uuid::Uuid;
use anyhow::{Context, Result};

pub struct Session {
    pub id: Uuid,
    pub dir: PathBuf,
}

impl Session {
    pub fn new(vault_dir: &Path) -> Self {
        let id = Uuid::new_v4();
        let dir = vault_dir.join(format!("session-{}", id));
        Session { id, dir }
    }

    pub fn pid_file(&self) -> PathBuf {
        self.dir.join(".pid")
    }

    pub fn write_pid(&self) -> Result<()> {
        let pid = std::process::id();
        std::fs::write(self.pid_file(), pid.to_string())
            .with_context(|| format!("Failed to write PID file: {}", self.pid_file().display()))?;
        Ok(())
    }

    /// Read PID from a session directory's .pid file.
    pub fn read_pid(session_dir: &Path) -> Option<u32> {
        let content = std::fs::read_to_string(session_dir.join(".pid")).ok()?;
        content.trim().parse().ok()
    }

    /// Returns true if the process with the given PID is still alive.
    pub fn is_pid_alive(pid: u32) -> bool {
        // kill(pid, 0) returns 0 if process exists, -1 with ESRCH if not
        unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_session_new_unique_ids() {
        let tmp = TempDir::new().unwrap();
        let vault_dir = tmp.path().to_path_buf();
        let s1 = Session::new(&vault_dir);
        let s2 = Session::new(&vault_dir);
        assert_ne!(s1.id, s2.id);
    }

    #[test]
    fn test_session_dir_path() {
        let tmp = TempDir::new().unwrap();
        let vault_dir = tmp.path().to_path_buf();
        let session = Session::new(&vault_dir);
        let dir_name = session.dir.file_name().unwrap().to_string_lossy();
        assert!(dir_name.starts_with("session-"), "dir name was: {}", dir_name);
    }

    #[test]
    fn test_write_and_read_pid() {
        let tmp = TempDir::new().unwrap();
        let vault_dir = tmp.path().to_path_buf();
        let session = Session::new(&vault_dir);
        std::fs::create_dir_all(&session.dir).unwrap();

        session.write_pid().unwrap();

        let read_pid = Session::read_pid(&session.dir).unwrap();
        assert_eq!(read_pid, std::process::id());
    }

    #[test]
    fn test_read_pid_missing_file_returns_none() {
        let tmp = TempDir::new().unwrap();
        let dir = tmp.path().to_path_buf();
        assert!(Session::read_pid(&dir).is_none());
    }

    #[test]
    fn test_is_pid_alive_current_process() {
        let pid = std::process::id();
        assert!(Session::is_pid_alive(pid), "current process should be alive");
    }

    #[test]
    fn test_is_pid_alive_dead_pid() {
        // PID 99999999 is virtually guaranteed to not exist
        assert!(!Session::is_pid_alive(99999999));
    }
}
