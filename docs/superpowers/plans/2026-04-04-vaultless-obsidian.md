# vaultless-obsidian Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a Rust CLI that symlinks any file/directory into a managed Obsidian vault session dir, launches Obsidian via URI scheme, and cleans up on Ctrl-C.

**Architecture:** Single binary with four modules — `session` (UUID + PID), `vault` (dir management + symlinks + orphan cleanup), `obsidian` (URI construction behind a trait for testability), and `main` (wiring + signal handling). The managed vault lives at `~/.vaultless-obsidian/vaultless-obsidian-vault/`.

**Tech Stack:** Rust 2021, `uuid` v1 (v4 feature), `ctrlc` v3, `anyhow` v1, `urlencoding` v2, `libc` v0.2; dev: `tempfile` v3.

---

### Task 1: Bootstrap repo

**Files:**
- Create: `Cargo.toml`
- Create: `.gitignore`
- Create: `LICENSE`
- Create: `README.md`
- Create: `src/main.rs` (stub)

- [ ] **Step 1: Initialize cargo project**

```bash
cd /Users/pujunru/Development/vaultless-obsidian
cargo init --name vaultless-obsidian
```

Expected: creates `Cargo.toml`, `src/main.rs`.

- [ ] **Step 2: Set dependencies in Cargo.toml**

Replace the `[dependencies]` section in `Cargo.toml`:

```toml
[package]
name = "vaultless-obsidian"
version = "0.1.0"
edition = "2021"

[[bin]]
name = "vaultless-obsidian"
path = "src/main.rs"

[dependencies]
uuid = { version = "1", features = ["v4"] }
ctrlc = "3"
anyhow = "1"
urlencoding = "2"
libc = "0.2"

[dev-dependencies]
tempfile = "3"
```

- [ ] **Step 3: Create .gitignore**

```
/target
Cargo.lock
```

(Keep `Cargo.lock` out of VCS for libraries; this is a binary but we'll let users manage lock files.)

Actually for a binary crate, commit Cargo.lock. Remove `Cargo.lock` from `.gitignore`:

```
/target
```

- [ ] **Step 4: Create LICENSE (MIT)**

```
MIT License

Copyright (c) 2026 vaultless-obsidian contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

- [ ] **Step 5: Create README.md**

```markdown
# vaultless-obsidian

Use Obsidian as a standalone markdown viewer for any file or directory, without manually managing vaults.

## How it works

`vaultless-obsidian` manages a single vault at `~/.vaultless-obsidian/vaultless-obsidian-vault/`. Each invocation creates a UUID-named session subdirectory, symlinks your target into it, and opens it in Obsidian. When you press Ctrl-C, the session is cleaned up.

Multiple sessions can run in parallel.

## First-time setup

On first run, Obsidian will not know about the managed vault. Run:

```bash
open ~/.vaultless-obsidian/vaultless-obsidian-vault/
```

Then in Obsidian choose "Open folder as vault" and select that directory. After that, `vaultless-obsidian` will work automatically.

## Installation

```bash
cargo install --path .
```

## Usage

```bash
vaultless-obsidian /path/to/file.md
vaultless-obsidian /path/to/directory
```

Press Ctrl-C to end the session and clean up.
```

- [ ] **Step 6: Stub out src/main.rs**

```rust
fn main() {
    println!("vaultless-obsidian");
}
```

- [ ] **Step 7: Verify it compiles**

```bash
cargo build
```

Expected: compiles without errors.

- [ ] **Step 8: Commit**

```bash
git add Cargo.toml Cargo.lock .gitignore LICENSE README.md src/main.rs
git commit -m "chore: bootstrap cargo project with dependencies"
```

---

### Task 2: `session` module — Session struct, UUID, PID file, liveness check

**Files:**
- Create: `src/session.rs`
- Modify: `src/main.rs` (add `mod session;`)

- [ ] **Step 1: Write failing test for Session::new**

Create `src/session.rs`:

```rust
use std::path::PathBuf;
use uuid::Uuid;
use anyhow::{Context, Result};

pub struct Session {
    pub id: Uuid,
    pub dir: PathBuf,
}

impl Session {
    pub fn new(vault_dir: &PathBuf) -> Self {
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
    pub fn read_pid(session_dir: &PathBuf) -> Option<u32> {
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
```

- [ ] **Step 2: Add `mod session;` and `extern crate libc;` to main.rs**

```rust
mod session;

fn main() {
    println!("vaultless-obsidian");
}
```

- [ ] **Step 3: Run tests**

```bash
cargo test session
```

Expected: all 6 session tests pass.

- [ ] **Step 4: Commit**

```bash
git add src/session.rs src/main.rs
git commit -m "feat: add session module with UUID, PID file, and liveness check"
```

---

### Task 3: `obsidian` module — UriLauncher trait, MacOsLauncher, URI builder

**Files:**
- Create: `src/obsidian.rs`
- Modify: `src/main.rs` (add `mod obsidian;`)

- [ ] **Step 1: Write obsidian.rs with tests**

```rust
use anyhow::{Context, Result};

/// Vault name as registered in Obsidian and used in obsidian:// URIs.
pub const VAULT_NAME: &str = "vaultless-obsidian-vault";

pub trait UriLauncher {
    fn launch(&self, uri: &str) -> Result<()>;
}

/// Fires URIs via macOS `open` command.
pub struct MacOsLauncher;

impl UriLauncher for MacOsLauncher {
    fn launch(&self, uri: &str) -> Result<()> {
        let status = std::process::Command::new("open")
            .arg(uri)
            .status()
            .context("Failed to execute `open` command")?;
        if !status.success() {
            anyhow::bail!("`open` exited with status: {}", status);
        }
        Ok(())
    }
}

/// Builds an `obsidian://open` URI for a file inside a session directory.
///
/// # Arguments
/// - `vault_name`: registered Obsidian vault name (e.g. "vaultless-obsidian-vault")
/// - `session_name`: session directory name (e.g. "session-<uuid>")
/// - `basename`: filename/dirname symlinked into the session dir (e.g. "notes.md")
///
/// # Returns
/// URI like `obsidian://open?vault=vaultless-obsidian-vault&file=session-<uuid>/notes.md`
pub fn build_open_uri(vault_name: &str, session_name: &str, basename: &str) -> String {
    let encoded_vault = urlencoding::encode(vault_name);
    let encoded_session = urlencoding::encode(session_name);
    let encoded_basename = urlencoding::encode(basename);
    format!(
        "obsidian://open?vault={}&file={}/{}",
        encoded_vault, encoded_session, encoded_basename
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_open_uri_simple() {
        let uri = build_open_uri("vaultless-obsidian-vault", "session-abc123", "notes.md");
        assert_eq!(
            uri,
            "obsidian://open?vault=vaultless-obsidian-vault&file=session-abc123/notes.md"
        );
    }

    #[test]
    fn test_build_open_uri_encodes_spaces_in_basename() {
        let uri = build_open_uri("vaultless-obsidian-vault", "session-abc123", "my notes.md");
        assert!(uri.contains("my%20notes.md"), "uri was: {}", uri);
    }

    #[test]
    fn test_build_open_uri_encodes_vault_name() {
        let uri = build_open_uri("my vault", "session-abc123", "file.md");
        assert!(uri.contains("vault=my%20vault"), "uri was: {}", uri);
    }

    #[test]
    fn test_build_open_uri_encodes_session_name() {
        let uri = build_open_uri("vault", "session-a b c", "file.md");
        assert!(uri.contains("session-a%20b%20c"), "uri was: {}", uri);
    }

    struct NoOpLauncher;
    impl UriLauncher for NoOpLauncher {
        fn launch(&self, _uri: &str) -> anyhow::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn test_noop_launcher_succeeds() {
        let launcher = NoOpLauncher;
        launcher.launch("obsidian://open?vault=test&file=foo").unwrap();
    }
}
```

- [ ] **Step 2: Add `mod obsidian;` to main.rs**

```rust
mod session;
mod obsidian;

fn main() {
    println!("vaultless-obsidian");
}
```

- [ ] **Step 3: Run tests**

```bash
cargo test obsidian
```

Expected: all 5 obsidian tests pass.

- [ ] **Step 4: Commit**

```bash
git add src/obsidian.rs src/main.rs
git commit -m "feat: add obsidian module with URI builder and UriLauncher trait"
```

---

### Task 4: `vault` module — vault dir, session creation, symlink, orphan cleanup

**Files:**
- Create: `src/vault.rs`
- Modify: `src/main.rs` (add `mod vault;`)

- [ ] **Step 1: Write vault.rs with tests**

```rust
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

        // Create a real target file
        let target_dir = TempDir::new().unwrap();
        let target_file = target_dir.path().join("notes.md");
        std::fs::write(&target_file, "# hello").unwrap();

        let link = vault.symlink_target(&session, &target_file).unwrap();
        assert!(link.exists(), "symlink should resolve to existing file");
        assert_eq!(link.file_name().unwrap(), "notes.md");

        // Verify it's a symlink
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
```

- [ ] **Step 2: Add `mod vault;` to main.rs**

```rust
mod session;
mod obsidian;
mod vault;

fn main() {
    println!("vaultless-obsidian");
}
```

- [ ] **Step 3: Run tests**

```bash
cargo test vault
```

Expected: all 9 vault tests pass.

- [ ] **Step 4: Commit**

```bash
git add src/vault.rs src/main.rs
git commit -m "feat: add vault module with session management, symlinks, and orphan cleanup"
```

---

### Task 5: `main.rs` — wire everything together with arg parsing and Ctrl-C

**Files:**
- Modify: `src/main.rs`

- [ ] **Step 1: Write main.rs**

Note: modules are declared directly here via `mod`. In Task 6 we introduce `src/lib.rs` and switch `main.rs` to import from the library crate — this avoids a compile break before `lib.rs` exists.

```rust
mod obsidian;
mod session;
mod vault;

use anyhow::{Context, Result};
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        anyhow::bail!("Usage: vaultless-obsidian <file-or-directory>");
    }

    // Resolve target to absolute path, validating it exists
    let target = PathBuf::from(&args[1])
        .canonicalize()
        .with_context(|| format!("Path does not exist or is inaccessible: {}", args[1]))?;

    let basename = target
        .file_name()
        .context("Target path has no file name component")?
        .to_string_lossy()
        .into_owned();

    // Open managed vault, clean up any orphaned sessions from prior crashes
    let vault = vault::Vault::open()?;
    vault.cleanup_orphaned_sessions()?;

    // Create session: UUID dir + PID file + symlink
    let session = vault.create_session()?;
    vault.symlink_target(&session, &target)?;

    // Build and fire obsidian:// URI
    let session_name = format!("session-{}", session.id);
    let uri = obsidian::build_open_uri(obsidian::VAULT_NAME, &session_name, &basename);

    let launcher = obsidian::MacOsLauncher;
    obsidian::UriLauncher::launch(&launcher, &uri)?;

    eprintln!("Session open. Press Ctrl-C to close and clean up.");

    // Block until Ctrl-C
    let running = Arc::new(AtomicBool::new(true));
    let r = running.clone();
    ctrlc::set_handler(move || {
        r.store(false, Ordering::SeqCst);
    })
    .context("Failed to set Ctrl-C handler")?;

    while running.load(Ordering::SeqCst) {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }

    eprintln!("\nCleaning up session...");
    vault.cleanup_session(&session)?;
    eprintln!("Done.");

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("Error: {:#}", e);
        std::process::exit(1);
    }
}
```

- [ ] **Step 2: Build and smoke-test**

```bash
cargo build
```

Expected: compiles without errors or warnings.

Run with no args and verify the usage error:

```bash
./target/debug/vaultless-obsidian 2>&1
```

Expected output:
```
Error: Usage: vaultless-obsidian <file-or-directory>
```

Run with a non-existent path:

```bash
./target/debug/vaultless-obsidian /nonexistent/path 2>&1
```

Expected: error message about path not existing, exit code 1.

- [ ] **Step 3: Commit**

```bash
git add src/main.rs
git commit -m "feat: implement main entrypoint with arg parsing, session lifecycle, and Ctrl-C cleanup"
```

---

### Task 6: Integration test — full session lifecycle

**Files:**
- Create: `tests/integration_test.rs`

- [ ] **Step 1: Write integration test**

```rust
use std::path::PathBuf;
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
```

- [ ] **Step 2: Expose modules for integration tests via lib.rs**

Integration tests in `tests/` import from the crate as a library. Introduce `src/lib.rs` and update `main.rs` and `Cargo.toml` to wire it up.

Create `src/lib.rs`:

```rust
pub mod obsidian;
pub mod session;
pub mod vault;
```

Update `src/main.rs` — remove the `mod` declarations and import from the library crate instead:

```rust
use vaultless_obsidian::obsidian;
use vaultless_obsidian::vault;

use anyhow::{Context, Result};
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        anyhow::bail!("Usage: vaultless-obsidian <file-or-directory>");
    }

    let target = PathBuf::from(&args[1])
        .canonicalize()
        .with_context(|| format!("Path does not exist or is inaccessible: {}", args[1]))?;

    let basename = target
        .file_name()
        .context("Target path has no file name component")?
        .to_string_lossy()
        .into_owned();

    let vault = vault::Vault::open()?;
    vault.cleanup_orphaned_sessions()?;

    let session = vault.create_session()?;
    vault.symlink_target(&session, &target)?;

    let session_name = format!("session-{}", session.id);
    let uri = obsidian::build_open_uri(obsidian::VAULT_NAME, &session_name, &basename);

    let launcher = obsidian::MacOsLauncher;
    obsidian::UriLauncher::launch(&launcher, &uri)?;

    eprintln!("Session open. Press Ctrl-C to close and clean up.");

    let running = Arc::new(AtomicBool::new(true));
    let r = running.clone();
    ctrlc::set_handler(move || {
        r.store(false, Ordering::SeqCst);
    })
    .context("Failed to set Ctrl-C handler")?;

    while running.load(Ordering::SeqCst) {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }

    eprintln!("\nCleaning up session...");
    vault.cleanup_session(&session)?;
    eprintln!("Done.");

    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("Error: {:#}", e);
        std::process::exit(1);
    }
}
```

Update `Cargo.toml` to declare both lib and bin targets:

```toml
[package]
name = "vaultless-obsidian"
version = "0.1.0"
edition = "2021"

[lib]
name = "vaultless_obsidian"
path = "src/lib.rs"

[[bin]]
name = "vaultless-obsidian"
path = "src/main.rs"

[dependencies]
uuid = { version = "1", features = ["v4"] }
ctrlc = "3"
anyhow = "1"
urlencoding = "2"
libc = "0.2"

[dev-dependencies]
tempfile = "3"
```

- [ ] **Step 3: Run all tests**

```bash
cargo test
```

Expected: all unit tests and integration tests pass. Output should show something like:

```
test obsidian::tests::test_build_open_uri_simple ... ok
test obsidian::tests::test_build_open_uri_encodes_spaces_in_basename ... ok
test obsidian::tests::test_build_open_uri_encodes_vault_name ... ok
test obsidian::tests::test_build_open_uri_encodes_session_name ... ok
test obsidian::tests::test_noop_launcher_succeeds ... ok
test session::tests::test_session_new_unique_ids ... ok
test session::tests::test_session_dir_path ... ok
test session::tests::test_write_and_read_pid ... ok
test session::tests::test_read_pid_missing_file_returns_none ... ok
test session::tests::test_is_pid_alive_current_process ... ok
test session::tests::test_is_pid_alive_dead_pid ... ok
test vault::tests::test_create_session_creates_dir ... ok
test vault::tests::test_create_session_writes_pid_file ... ok
test vault::tests::test_create_session_parallel_unique_dirs ... ok
test vault::tests::test_symlink_target_file ... ok
test vault::tests::test_symlink_target_directory ... ok
test vault::tests::test_cleanup_session_removes_dir ... ok
test vault::tests::test_cleanup_orphaned_sessions_removes_dead_pid ... ok
test vault::tests::test_cleanup_orphaned_sessions_leaves_live_pid ... ok
test vault::tests::test_cleanup_orphaned_sessions_removes_no_pid_file ... ok
test test_full_session_lifecycle_file ... ok
test test_full_session_lifecycle_directory ... ok
test test_parallel_sessions_do_not_interfere ... ok
test test_orphan_cleanup_removes_dead_sessions ... ok
```

- [ ] **Step 4: Commit**

```bash
git add src/lib.rs src/main.rs tests/integration_test.rs Cargo.toml Cargo.lock
git commit -m "feat: add integration tests and expose lib crate"
```

---

### Task 7: CI workflow and GitHub repo

**Files:**
- Create: `.github/workflows/ci.yml`

- [ ] **Step 1: Create CI workflow**

```yaml
name: CI

on:
  push:
    branches: [main]
  pull_request:
    branches: [main]

jobs:
  test:
    runs-on: macos-latest
    steps:
      - uses: actions/checkout@v4
      - name: Install Rust stable
        uses: dtolnay/rust-toolchain@stable
        with:
          components: clippy
      - name: Cache cargo
        uses: actions/cache@v4
        with:
          path: |
            ~/.cargo/registry
            ~/.cargo/git
            target
          key: ${{ runner.os }}-cargo-${{ hashFiles('**/Cargo.lock') }}
      - name: cargo test
        run: cargo test --all
      - name: cargo clippy
        run: cargo clippy --all -- -D warnings
```

- [ ] **Step 2: Commit workflow**

```bash
git add .github/workflows/ci.yml
git commit -m "ci: add GitHub Actions workflow for test and clippy"
```

- [ ] **Step 3: Create public GitHub repo and push**

```bash
gh repo create vaultless-obsidian --public --source=. --remote=origin --push
```

Expected: repo created at `https://github.com/<your-username>/vaultless-obsidian` and all commits pushed.

- [ ] **Step 4: Verify CI passes**

```bash
gh run list --limit 5
```

Wait for the workflow run to complete:

```bash
gh run watch
```

Expected: CI run shows green (test + clippy both pass).
