use tempfile::TempDir;
use vaultless_obsidian::obsidian::{build_open_uri, UriLauncher, VAULT_NAME};
use vaultless_obsidian::vault::Vault;

struct NoOpLauncher;
impl UriLauncher for NoOpLauncher {
    fn launch(&self, _uri: &str) -> anyhow::Result<()> {
        Ok(())
    }
}

#[test]
fn test_full_session_lifecycle_file() {
    // Set up: a real target file and a temporary vault
    let target_dir = TempDir::new().unwrap();
    let target_file = target_dir.path().join("readme.md");
    std::fs::write(&target_file, "# hello").unwrap();

    let vault_tmp = TempDir::new().unwrap();
    let vault = Vault::open_at(vault_tmp.path().to_path_buf()).unwrap();

    // Create session
    let session = vault.create_session().unwrap();
    assert!(session.dir.exists());

    // Symlink
    let link = vault.symlink_target(&session, &target_file).unwrap();
    assert!(link.exists(), "symlink should resolve");
    let meta = std::fs::symlink_metadata(&link).unwrap();
    assert!(meta.file_type().is_symlink());

    // URI construction (no real Obsidian launch)
    let session_name = format!("session-{}", session.id);
    let uri = build_open_uri(VAULT_NAME, &session_name, "readme.md");
    assert!(uri.starts_with("obsidian://open?vault=vaultless-obsidian-vault&file="));
    assert!(uri.contains("readme.md"));
    NoOpLauncher.launch(&uri).unwrap();

    // Cleanup
    vault.cleanup_session(&session).unwrap();
    assert!(!session.dir.exists(), "session dir should be gone");
}

#[test]
fn test_full_session_lifecycle_directory() {
    let target_dir = TempDir::new().unwrap();
    let notes_dir = target_dir.path().join("my-notes");
    std::fs::create_dir(&notes_dir).unwrap();
    std::fs::write(notes_dir.join("file.md"), "content").unwrap();

    let vault_tmp = TempDir::new().unwrap();
    let vault = Vault::open_at(vault_tmp.path().to_path_buf()).unwrap();

    let session = vault.create_session().unwrap();
    let link = vault.symlink_target(&session, &notes_dir).unwrap();
    assert!(link.exists());

    let meta = std::fs::symlink_metadata(&link).unwrap();
    assert!(meta.file_type().is_symlink());

    vault.cleanup_session(&session).unwrap();
    assert!(!session.dir.exists());
}

#[test]
fn test_parallel_sessions_do_not_interfere() {
    let target_dir = TempDir::new().unwrap();
    let file1 = target_dir.path().join("a.md");
    let file2 = target_dir.path().join("b.md");
    std::fs::write(&file1, "a").unwrap();
    std::fs::write(&file2, "b").unwrap();

    let vault_tmp = TempDir::new().unwrap();
    let vault = Vault::open_at(vault_tmp.path().to_path_buf()).unwrap();

    let s1 = vault.create_session().unwrap();
    let s2 = vault.create_session().unwrap();
    assert_ne!(s1.dir, s2.dir);

    vault.symlink_target(&s1, &file1).unwrap();
    vault.symlink_target(&s2, &file2).unwrap();

    // Clean up s1, s2 should survive
    vault.cleanup_session(&s1).unwrap();
    assert!(!s1.dir.exists());
    assert!(s2.dir.exists(), "s2 should still be alive");

    vault.cleanup_session(&s2).unwrap();
    assert!(!s2.dir.exists());
}

#[test]
fn test_orphan_cleanup_removes_dead_sessions() {
    let vault_tmp = TempDir::new().unwrap();
    let vault = Vault::open_at(vault_tmp.path().to_path_buf()).unwrap();

    // Create two sessions: one with a dead PID, one live
    let dead_session = vault.create_session().unwrap();
    std::fs::write(dead_session.pid_file(), "99999999").unwrap(); // dead PID

    let live_session = vault.create_session().unwrap();
    // live_session has real PID from create_session

    vault.cleanup_orphaned_sessions().unwrap();

    assert!(!dead_session.dir.exists(), "dead session should be cleaned up");
    assert!(live_session.dir.exists(), "live session should survive");

    // Cleanup remaining
    vault.cleanup_session(&live_session).unwrap();
}
