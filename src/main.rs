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
