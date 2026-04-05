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
