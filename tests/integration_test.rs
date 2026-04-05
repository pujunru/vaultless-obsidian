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
    let target_dir = TempDir::new().unwrap();
    let target_file = target_dir.path().join("readme.md");
    std::fs::write(&target_file, "# hello").unwrap();

    let vault_tmp = TempDir::new().unwrap();
    let vault = Vault::open_at(vault_tmp.path().to_path_buf()).unwrap();

    let session = vault.create_session().unwrap();
    assert!(session.dir.exists());

    let info = vault.symlink_target(&session, &target_file).unwrap();

    // For a file target: symlink points to parent dir, file is accessible within it
    assert!(info.link_path.is_dir(), "link_path should resolve to a directory (parent dir symlink)");
    let meta = std::fs::symlink_metadata(&info.link_path).unwrap();
    assert!(meta.file_type().is_symlink());
    assert!(info.link_path.join("readme.md").exists(), "file reachable via parent dir symlink");

    // vault_relative_path contains session/parent/file — used for URI
    assert!(info.vault_relative_path.contains("readme.md"));
    let uri = build_open_uri(VAULT_NAME, &info.vault_relative_path);
    assert!(uri.starts_with("obsidian://open?vault=vaultless-obsidian-vault&file="));
    assert!(uri.contains("readme.md"));
    NoOpLauncher.launch(&uri).unwrap();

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
    let info = vault.symlink_target(&session, &notes_dir).unwrap();

    // For a directory target: symlink points directly to the dir
    assert!(info.link_path.is_dir());
    let meta = std::fs::symlink_metadata(&info.link_path).unwrap();
    assert!(meta.file_type().is_symlink());

    let session_name = format!("session-{}", session.id);
    assert_eq!(info.vault_relative_path, format!("{}/my-notes", session_name));

    vault.cleanup_session(&session).unwrap();
    assert!(!session.dir.exists());
}

#[test]
fn test_parallel_sessions_do_not_interfere() {
    // Two files in the same parent dir — parallel sessions each get their own UUID session dir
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

    let dead_session = vault.create_session().unwrap();
    std::fs::write(dead_session.pid_file(), "99999999").unwrap();

    let live_session = vault.create_session().unwrap();

    vault.cleanup_orphaned_sessions().unwrap();

    assert!(!dead_session.dir.exists(), "dead session should be cleaned up");
    assert!(live_session.dir.exists(), "live session should survive");

    vault.cleanup_session(&live_session).unwrap();
}
