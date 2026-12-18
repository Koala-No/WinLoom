## Better AI Windows — Agent Environment Reference

- **Asset Map (Disk = Truth)**: Start at `{root_map}` or run `zone find <keyword>` / `zone audit`.
- **Golden CLIs in PATH**: {clis}
- **Fast Search**: Prefer `es -n 20 <keyword>` (Everything NTFS index) over slow recursive scans; use `rg`, `fd`, and `jq` for code and JSON.
- **User-Space Package Manager**: `scoop` (`{scoop_dir}`, zero-UAC installs).
- **OS Guarantees**: UTF-8 PowerShell profile + `PYTHONUTF8=1`, non-interactive pagers (`GIT_PAGER=cat`, `BAT_PAGING=never`).
