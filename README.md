# vaultless-obsidian

Use Obsidian as a standalone markdown viewer for any file or directory, without manually managing vaults.

## How it works

`vaultless-obsidian` manages a single vault at `~/.vaultless-obsidian/vaultless-obsidian-vault/`. Each invocation creates a UUID-named session subdirectory, symlinks your target into it, and opens it in Obsidian. When you press Ctrl-C, the session is cleaned up.

Multiple sessions can run in parallel.

## First-time setup

On first run, Obsidian will not know about the managed vault. Open the vault once to register it:

```bash
open ~/.vaultless-obsidian/vaultless-obsidian-vault/
```

Then in Obsidian choose **Open folder as vault** and select that directory. After that, `vaultless-obsidian` will work automatically.

## Installation

```bash
cargo install --path .
```

## Usage

```bash
vaultless-obsidian /path/to/file.md
vaultless-obsidian /path/to/directory
```

Press **Ctrl-C** to end the session and clean up.

## License

MIT
