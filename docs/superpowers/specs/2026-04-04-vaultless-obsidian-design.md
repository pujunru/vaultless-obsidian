# vaultless-obsidian Design Spec

**Date:** 2026-04-04
**Status:** Approved

## Problem

Obsidian requires a registered vault to open any file. This prevents using Obsidian as a standalone markdown viewer for arbitrary files/directories on disk.

## Solution

A Rust CLI (`vaultless-obsidian`) that manages a single long-lived vault at `~/.vaultless-obsidian/vault/`. Each invocation creates a UUID-named session subdirectory, symlinks the target file/directory into it, launches Obsidian via the `obsidian://` URI scheme, then blocks until Ctrl-C — at which point it cleans up the session dir.

## Architecture

Single Rust binary. Three modules:

- **`vault`** — manages `~/.vaultless-obsidian/vault/`, creates/destroys session subdirs and symlinks, detects orphaned sessions
- **`session`** — owns session lifecycle: UUID generation, PID file read/write, stale-session detection
- **`obsidian`** — constructs and fires `obsidian://open` URI via `open` (macOS)

## Vault Location

`~/.vaultless-obsidian/vault/` (hardcoded, no config needed).

The vault directory name used in the Obsidian URI is `vaultless-obsidian-vault` (the directory's basename).

On first run: fire `obsidian://open?vault=vaultless-obsidian-vault` to prompt Obsidian to register the vault, then proceed.

## Session Lifecycle

```
vaultless-obsidian <path>
        │
        ▼
1. Resolve <path> to absolute, validate it exists
        │
        ▼
2. Scan vault for orphaned sessions (session dirs whose .pid is dead) → delete them
        │
        ▼
3. Create: ~/.vaultless-obsidian/vault/session-<uuid>/
   Write:  ~/.vaultless-obsidian/vault/session-<uuid>/.pid  (current PID)
        │
        ▼
4. Create symlink: session-<uuid>/<basename> → <absolute-path>
   (for files: symlink the file directly; for dirs: symlink the dir directly)
        │
        ▼
5. Fire: open "obsidian://open?vault=vaultless-obsidian-vault&file=session-<uuid>%2F<basename>"
        │
        ▼
6. Block on Ctrl-C signal
        │
     Ctrl-C
        │
        ▼
7. Remove session dir recursively (symlink + .pid + dir)
        │
        ▼
8. Exit 0
```

## Parallel Sessions

Multiple invocations may run simultaneously. Each gets its own UUID session dir. They share the same vault. Cleanup removes only the calling process's session dir.

## Error Handling

| Condition | Behavior |
|-----------|----------|
| Path does not exist | Print error, exit 1 |
| Vault dir creation fails | Print error, exit 1 |
| Symlink creation fails | Cleanup session dir, exit 1 |
| `open` URI fails | Cleanup session dir, exit 1 |
| Ctrl-C during cleanup | Best-effort cleanup, log warning, exit 1 |

## Testing Strategy

- **Unit — `vault` module:** session dir creation, symlink creation, orphan detection/cleanup
- **Unit — `session` module:** UUID format, PID file write/read
- **Unit — `obsidian` module:** URI construction (vault name encoding, file path encoding)
- **Integration:** full lifecycle — create session → assert symlink exists → trigger cleanup → assert session dir removed
- Obsidian URI firing is behind a trait (`UriLauncher`) so tests can inject a no-op mock

## Repo Bootstrap

- `cargo init` binary crate, crate name `vaultless-obsidian`
- Dependencies: `uuid` (v4 feature), `ctrlc`, `anyhow`
- MIT license
- `README.md` with installation and usage
- `.github/workflows/ci.yml`: `cargo test` + `cargo clippy` on push/PR
- Published to GitHub as a public repo (`gh repo create`)
