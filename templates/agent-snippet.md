## Better AI Windows — Agent Environment Reference

- **CLI**: `baw doctor` (read-only snapshot + before/after report), `baw zone`, `baw agent-sync`, `baw privacy-gate` — one Rust binary, no Python.
- **Asset Map (Disk = Truth)**: Start at `{root_map}` or run `baw zone find <keyword>` / `baw zone audit` (or `zone ...` when the shim is installed).
- **Golden CLIs in PATH**: {clis}
- **Fast Search**: Prefer `es -n 20 <keyword>` (Everything NTFS index) over slow recursive scans; use `rg`, `fd`, and `jq` for code and JSON.
- **User-Space Package Manager**: `scoop` (`{scoop_dir}`, zero-UAC installs).
- **OS Guarantees**: UTF-8 PowerShell profile + `PYTHONUTF8=1`, non-interactive pagers (`GIT_PAGER=cat`, `BAT_PAGING=never`).
