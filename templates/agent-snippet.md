## WinLoom (经纬) — Agent Environment Reference

- **CLI**: `wloom doctor` (prescriptive snapshot + before/after report), `wloom tools`, `wloom zone`, `wloom agent-sync`, `wloom self-install`, `wloom privacy-gate` — single Rust binary, no Python.
- **Asset Map (Disk = Truth)**: Start at `{root_map}` or run `wloom zone find <keyword>` / `wloom zone audit` (or `zone ...` when installed via `wloom self-install`).
- **Golden CLIs in PATH**: {clis}
- **Fast Search**: Prefer `es -n 20 <keyword>` (Everything NTFS index) over slow recursive scans; use `rg`, `fd`, and `jq` for code and JSON.
- **User-Space Package Manager**: `scoop` (`{scoop_dir}`, zero-UAC installs) or `winget` (`wloom tools`).
- **OS & Git Guarantees**: UTF-8 PowerShell profile + `PYTHONUTF8=1`, Git `core.longpaths=true` & `core.quotepath=false` (UTF-8 paths), non-interactive pagers (`GIT_PAGER=cat`, `BAT_PAGING=never`).

- **Linux workflow**: Offer Standard or Developer, then Mac-feel or Linux-desktop. Preview `wloom xdg --dry-run`, `wloom tools --tools mise,chezmoi` and `wloom export --include-linux-cli --json`. Ask before changing profiles, installing apps or editing WSL. Use `coreutils <subcmd>` to preserve shell aliases.
