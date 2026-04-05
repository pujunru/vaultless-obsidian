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

/// Builds an `obsidian://open` URI for a path inside the vault.
///
/// # Arguments
/// - `vault_name`: registered Obsidian vault name (e.g. "vaultless-obsidian-vault")
/// - `vault_relative_path`: path relative to vault root, using `/` as separator
///   (e.g. "session-<uuid>/parent-dir/notes.md" or "session-<uuid>/mydir")
///
/// Each path component is percent-encoded; `/` separators are preserved.
pub fn build_open_uri(vault_name: &str, vault_relative_path: &str) -> String {
    let encoded_vault = urlencoding::encode(vault_name);
    let encoded_path: String = vault_relative_path
        .split('/')
        .map(|component| urlencoding::encode(component).into_owned())
        .collect::<Vec<_>>()
        .join("/");
    format!("obsidian://open?vault={}&file={}", encoded_vault, encoded_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_open_uri_simple() {
        let uri = build_open_uri("vaultless-obsidian-vault", "session-abc123/notes.md");
        assert_eq!(
            uri,
            "obsidian://open?vault=vaultless-obsidian-vault&file=session-abc123/notes.md"
        );
    }

    #[test]
    fn test_build_open_uri_encodes_spaces_in_filename() {
        let uri = build_open_uri("vaultless-obsidian-vault", "session-abc123/parent/my notes.md");
        assert!(uri.contains("my%20notes.md"), "uri was: {}", uri);
    }

    #[test]
    fn test_build_open_uri_encodes_vault_name() {
        let uri = build_open_uri("my vault", "session-abc123/file.md");
        assert!(uri.contains("vault=my%20vault"), "uri was: {}", uri);
    }

    #[test]
    fn test_build_open_uri_three_component_path() {
        let uri = build_open_uri("vault", "session-abc/parent dir/file.md");
        assert!(uri.contains("parent%20dir/file.md"), "uri was: {}", uri);
        assert!(uri.contains("file=session-abc/parent%20dir/file.md"), "uri was: {}", uri);
    }

    #[test]
    fn test_build_open_uri_does_not_encode_slash_separator() {
        let uri = build_open_uri("vault", "session-abc/dir/file.md");
        // slashes between components must be literal, not %2F
        assert!(uri.contains("session-abc/dir/file.md"), "uri was: {}", uri);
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
