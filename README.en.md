<img src="assets/winsprig.png" width="96" alt="WinSprig">

# WinSprig

An independent fork of [Better AI Windows](https://github.com/ziqingziqing/better-ai-windows) maintained by Koala-No. v1.2 adds optional developer setup.

[Download Windows x64](https://github.com/Koala-No/better-ai-windows/releases/latest) · Extract and run `.aw.exe doctor`


[![Platform: Windows 10/11](https://img.shields.io/badge/Platform-Windows%2010%2F11-0078D6.svg)](SKILL.md)
[![Agent-First](https://img.shields.io/badge/Agent--First-Skill%20%2B%20Modules-7C3AED.svg)](SKILL.md)
[![Rust core](https://img.shields.io/badge/Core-Rust%20baw.exe-B7410E.svg)](Cargo.toml)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

> **Turn any Windows 10/11 PC into a MacBook-grade, Agent-native workstation in one conversation.**  
> **Works across**: Claude Code · Antigravity · OpenAI Codex · Cursor · Windsurf · Cline · DeepSeek Harness (DSH)  
> [简体中文 README](README.md)

> **v1.1 (Rust core)**: the four Python helper scripts are retired and merged into **one native binary `baw.exe`** (`doctor` / `zone` / `agent-sync` / `privacy-gate`) — **zero runtime dependencies, no Python required**. OS-level changes still run through the six PowerShell modules (UTF-8 BOM, PS 5.1 & 7 compatible).

---

## Choose a setup mode

| Mode | When to use it | Start here |
| --- | --- | --- |
| Standard (default) | Set up the original Scoop utilities, search and Windows settings | Follow the quickstart below. Existing commands still work. |
| Developer | Pick tools on a new PC or reuse an existing development environment | Run the commands below from the repo. No Rust or Scoop required. |

For example, if you work with Python and Node.js, preview the machine first and then select just those managers.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\bootstrap.ps1 -Mode Developer
powershell -NoProfile -ExecutionPolicy Bypass -File .\bootstrap.ps1 -Mode Developer -Tools uv,nvm -Install
```

The default preview covers `uv,nvm,jvms,msys2,task`. You can also select `git,rg,fd,jq,fzf,bat,7z`. Installation requires both `-Tools` and `-Install`. Adding `-DryRun` always previews.

- `[reuse]` means the tool was found and will be skipped.
- `[missing]` means the tool was not found. Check PATH first if you use custom install locations.
- `[review]` flags possible conflicts with Node.js, Java or compiler installations. This stops the entire batch before it starts. Check those items and omit them when retrying.

<details>
<summary>Install locations, version selection and existing agent rules</summary>

Except for JVMS, installs use exact WinGet IDs and `--no-upgrade`. NVM and MSYS2 open their interactive installers. Installers may request elevation or update PATH. A failure stops the batch. Earlier installs remain and can be removed through Windows Installed Apps. Recheck in a new terminal.

Choose Python and Node.js versions for your project after installing uv and nvm. Install GCC, CMake and Ninja as needed in the [MSYS2 UCRT64 shell](https://www.msys2.org/). Use `MSYS2_ROOT` to locate a custom installation.

On x64 PowerShell, the script verifies the [JVMS v2.1.20](https://github.com/ystyle/jvms/releases/tag/v2.1.20) ZIP's SHA-256 and extracts the executable to `%USERPROFILE%\.better-ai-windows\tools\jvms\`. It never runs the elevated `jvms.exe init` or switches JDKs. Before initialization, remove the portable executable to undo this step.

You can run the two modes separately. For example, create a map with Standard's `-Modules zones`, then run `.\bootstrap.ps1 -Mode Developer -PrintRules` to reference it in a local rule draft. Add `-RootMap "path to an existing map"` to override it for this run. Review the output before adding it to Rulesync or your other local rule source. Keep machine paths out of public repos. Developer mode leaves agent files untouched.

</details>

## One-Sentence Quickstart (Agent-First)

Hand this prompt to **any AI Coding Agent** running on your Windows PC:

```text
Clone and read SKILL.md from https://github.com/Koala-No/better-ai-windows.
First run a read-only doctor check on my Windows PC, ask my preferences, and then upgrade my machine step by step.
```

Or run the read-only doctor check directly from PowerShell (`bootstrap.ps1` looks for `baw.exe` and, if Rust is installed, builds it with `cargo build --release`):

```powershell
git clone https://github.com/Koala-No/better-ai-windows.git
cd better-ai-windows
powershell -ExecutionPolicy Bypass -File .\bootstrap.ps1 -DoctorOnly
```

Or grab `baw.exe` from GitHub Releases, drop it at the repo root / on `PATH`, and run:

```powershell
baw doctor            # read-only environment check
baw doctor --json     # machine-readable snapshot
baw --version
```

---

## What's new in v1.1

- **Rust core `baw.exe`**: `doctor` (snapshot + before/after report), `zone` (block-zone asset tree), `agent-sync` (multi-agent rule sync / rollback), `privacy-gate` (anti-leak gate) in a single executable — no Python, no .NET, no Electron.
- **No more "install Python 3.12 first"**: v1.0 required a real Python before doing anything; v1.1 works out of the box (or one `cargo build --release`).
- **CI now runs `cargo test`**: 19 Rust unit tests + 9 integration smoke/integrity checks (PowerShell BOM, docs consistency, real-repo privacy gate).
- **Docs & SKILL switched to `baw <command>`**; the Windows-changing modules (01–04, 06) are unchanged and still reversible.

---

## What It Upgrades

1. **Environment Doctor & Before/After Report (`baw doctor`, `src/doctor.rs`)**: Captures `before.json` / `after.json` snapshots and renders a clean Markdown upgrade comparison report.
2. **User-Space Homebrew + Golden CLI Suite (`scripts/modules/01-cli-scoop.ps1`)**: Zero-UAC Scoop + `rg`, `fd`, `jq`, `fzf`, `bat`, `7z` + non-interactive pager guards (`GIT_PAGER=cat`, `BAT_PAGING=never`).
3. **Millisecond Whole-PC Search (`scripts/modules/02-search-everything.ps1`)**: Everything + `es` CLI (`mdfind` for Windows) — uses full NTFS real-time service when elevated or falls back to zero-UAC folder indexing; `-Restore` removes its autostart entry.
4. **OS Friction Removal (`scripts/modules/03-os-unlock.ps1`)**: Idempotent UTF-8 profiles for both PowerShell 5.1 & PowerShell 7 (with `-Rollback`), plus an inspectable `run-admin-unlock.ps1` (`-WhatIf` / `-Restore`) for Developer Mode, Win32 Long Paths, and the Everything NTFS service.
5. **Optional MacBook Feel (`scripts/modules/04-mac-feel.ps1`)**: Zero-DLL-patching QuickLook (spacebar preview) + Microsoft PowerToys (`winget --scope user`); `-Restore` removes its autostart entry.
6. **Universal Block-Zone Asset Tree (`baw zone`, `src/zone.rs`)**: Disk = Truth asset map (`ROOT_MAP.md` + `asset-tree.json` + `zone` CLI shim), safe `register-only` default, single-`C:`-drive aware (`%USERPROFILE%\AIWorkspace`).
7. **Zero-Side-Effect Privacy Tightening (`scripts/modules/06-privacy-safe.ps1`)**: Optional ad-ID / telemetry tightening with snapshot & `-Restore`. Strictly never touches Firewall, networking, proxies, VPNs, RDP, or GPU drivers.
8. **Multi-Agent Rule Synchronizer (`baw agent-sync`, `src/agent_sync.rs`)**: Safely injects an idempotent marked block (`<!-- BEGIN:better-ai-windows -->`) into `CLAUDE.md`, `GEMINI.md`, `AGENTS.md`, `~/.dsh/AGENTS.md` (DeepSeek Harness), and `.cursor/rules/` with automatic backups and one-click `rollback`.
9. **Anti-Leak Privacy Gate (`baw privacy-gate`, `src/privacy_gate.rs`)**: Scans tracked files and git commit metadata to prevent secrets, real user paths, LAN IPs, or personal emails from ever reaching public repositories.

---

## Verification

```powershell
cargo test
cargo build --release
.\target\release\baw.exe privacy-gate --repo .
```

GitHub Actions is enabled via `.github/workflows/ci.yml`: every push / PR runs `cargo test` (unit + integration, including the privacy gate on this repo) and a read-only `bootstrap.ps1 -DoctorOnly` smoke check on Windows.

## Contributors

- **Hanqing (汉卿)**
- **Gemini**
- **DeepSeek (肥鱼)**

License: [MIT](LICENSE)
