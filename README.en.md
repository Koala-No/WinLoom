<img src="assets/winloom.png" width="96" alt="WinLoom">

# WinLoom (经纬)

> **Weave any Windows 10/11 PC into a MacBook-grade, zero-friction, Agent-native workstation in one conversation.**

Independently maintained by **Koala-No**, evolved from [Better AI Windows](https://github.com/ziqingziqing/better-ai-windows) (formerly WinSprig). `v1.3` unifies the brand and native Rust CLI around `wloom.exe` while keeping seamless backward compatibility with legacy `.better-ai-windows` state directories, managed markers, and `baw` shims.

[Download Windows x64 Portable](https://github.com/Koala-No/WinLoom/releases/latest) · Extract and run `.\wloom.exe doctor` in PowerShell (or double-click `wloom.exe` directly)

[![Platform: Windows 10/11](https://img.shields.io/badge/Platform-Windows%2010%2F11-0078D6.svg)](SKILL.md)
[![Agent-First](https://img.shields.io/badge/Agent--First-Skill%20%2B%20Modules-7C3AED.svg)](SKILL.md)
[![Rust core](https://img.shields.io/badge/Core-Rust%20wloom.exe-0284C7.svg)](Cargo.toml)
[![License: MIT](https://img.shields.io/badge/License-MIT-10B981.svg)](LICENSE)

**Works across**: Claude Code · Antigravity · OpenAI Codex · Cursor · Windsurf · Cline · GitHub Copilot · DeepSeek Harness (DSH) · Built-in **Rulesync** protection
[简体中文 README](README.md)

---

## v1.4.0 · Linux tools on Windows

Choose Standard for workstation setup or Developer for a toolchain preview. Select Mac-feel for QuickLook and PowerToys or Linux-desktop for keyboard-driven windows. Start with the previews below. The last command writes a manifest, replacing the destination if present.

```powershell
.\wloom.exe doctor --json
.\wloom.exe xdg --dry-run
.\wloom.exe tools --tools mise,chezmoi --json
.\bootstrap.ps1 -Modules xdg,linux-cli,wsl-bridge,linux-desktop -DryRun
.\scripts\modules\08-linux-cli.ps1 -Group Terminal -ConfigureShell -DryRun
.\scripts\modules\05-linux-desktop.ps1 -Apps glazewm,wezterm -Install -DryRun
.\wloom.exe export --include-linux-cli --dsc .\workstation.dsc.yaml
```

- XDG creates `.config`, `.local/share` and `.cache` in your home directory. `wloom xdg --restore` restores user environment values and keeps files. `--no-registry` creates directories only.
- CLI defaults to Posix (`coreutils <subcmd>`, just, tldr). Choose Terminal, All or `-Tools eza,delta,yazi`. Auto prefers Scoop over WinGet. Removing `-DryRun` installs missing tools. `-ConfigureShell` enables interactive prompts. `-Rollback` removes only the managed block.
- Desktop requires `-Apps` and `-Install`. Choose GlazeWM, Flow Launcher, WezTerm or komorebi (commercial use requires a license). `-Autostart` is optional. `-Restore` removes managed startup entries and keeps applications.
- Review WSL mirrored networking, DNS tunneling, memory reclaim and sparse VHD settings with `09-wsl-bridge.ps1 -DryRun`. Use `-Restore` for the baseline. Run `wsl --shutdown` when ready. Optional `03-os-unlock.ps1 -IncludeNativeSudo` adds sudo settings to the generated admin script. Inspect it and preview with `-WhatIf` before elevation. Use its `-Restore` to revert.
- Review mise conflicts with nvm, fnm and jvms. Export includes detected WinGet packages, excluding portable JVMS. Review the DSC 0.2.0 manifest before running `winget configure .\workstation.dsc.yaml`.


## One-Sentence Quickstart (Agent-First)

Hand this prompt to **any AI Coding Agent** running on your Windows PC:

```text
Clone and read SKILL.md from https://github.com/Koala-No/WinLoom.
First run a read-only doctor check on my Windows PC, ask my preferences, and then upgrade my machine step by step.
```

Or drive `wloom.exe` directly from PowerShell (**single native Rust binary — zero Python, zero .NET, zero Electron**):

```powershell
.\wloom.exe doctor                # Prescriptive read-only check (missing CLIs, Everything 1.5a, Git/OS flags)
.\wloom.exe self-install          # Zero-UAC install of wloom + zone + baw shims into ~/.winloom/bin & User PATH
wloom tools --all                 # Millisecond developer toolchain check (uv/nvm/fnm/jvms/msys2/task/git/rg...)
wloom zone adopt D:\Env\ROOT_MAP.md   # Register an existing asset map without creating 10_AI_ZONES
```

---

## Choose a Setup Mode

| Mode | When to use it | Start here |
| --- | --- | --- |
| **Standard (default)** | Fresh PC: set up zero-UAC Scoop utilities, Everything search, UTF-8/Git unlock, and asset map | Run `.\bootstrap.ps1 -DoctorOnly` or let your Coding Agent follow `SKILL.md` |
| **Developer** | Pick language managers via WinGet (`uv/nvm/fnm/jvms/msys2/task`) or reuse an existing dev setup untouched | Run the commands below from the repo — no Rust or Scoop required |

For example, if you work with Python and Node.js, preview the machine first and then install only the managers you want:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\bootstrap.ps1 -Mode Developer
powershell -NoProfile -ExecutionPolicy Bypass -File .\bootstrap.ps1 -Mode Developer -Tools uv,nvm -Install
```

The default preview covers `uv,nvm,jvms,msys2,task`. You can also select `fnm,git,rg,fd,jq,fzf,bat,7z,gh,pwsh` (or inspect everything instantly via `wloom tools --all`). Installation requires both `-Tools` and `-Install`. Adding `-DryRun` always previews.

- `[reuse]` means the tool was detected (including standard user-install locations) and will be skipped.
- `[missing]` means the tool was not found. Check `PATH` first if you use custom install directories.
- `[review]` flags possible conflicts with existing Node.js, Java, or C/C++ toolchains and halts the batch safely before making changes.

<details>
<summary>Install locations, version selection, and Rulesync / local rule drafts</summary>

Except for JVMS, installs use exact WinGet IDs and `--no-upgrade`. NVM and MSYS2 open their interactive installers so you control locations. Reopen your terminal after installing to refresh `PATH`.

- Choose Python and Node.js versions per project after installing `uv` and `nvm`/`fnm`.
- Install GCC, CMake, and Ninja as needed in the [MSYS2 UCRT64 shell](https://www.msys2.org/) (use `MSYS2_ROOT` for custom locations).
- On x64 PowerShell, JVMS verifies the [JVMS v2.1.20](https://github.com/ystyle/jvms/releases/tag/v2.1.20) ZIP SHA-256 and extracts `jvms.exe` to `%USERPROFILE%\.winloom\tools\jvms\` without running elevated `jvms.exe init`.

To draft local developer tool rules for Rulesync or your rule files, run `wloom tools --print-rules` (or `.\bootstrap.ps1 -Mode Developer -PrintRules`), which automatically references any `ROOT_MAP.md` registered or adopted via `wloom zone`. Keep machine-specific paths out of public repos.

</details>

---

## What WinLoom Upgrades

1. **Prescriptive Doctor & Before/After Report (`wloom doctor`, `src/doctor.rs`)**: Detects drives & filesystems (NTFS vs ReFS Dev Drive), OS/Git flags, exact missing Core vs Optional CLIs, Everything `1.5a` named-instance IPC, installed Coding Agents + Rulesync, and renders Markdown comparison reports.
2. **Native Toolchain Inspector (`wloom tools`, `src/tools.rs` & `07-developer-tools.ps1`)**: Sub-20ms inspection of 15 developer tools (`uv, nvm, fnm, jvms, msys2, task, git, rg, fd, jq, fzf, bat, 7z, gh, pwsh`) with `--json` and `--print-rules`.
3. **Zero-UAC Self-Installer (`wloom self-install`, `src/self_install.rs`)**: Installs `wloom.exe`, `zone.cmd`, and a `baw.cmd` compatibility shim into `~/.winloom/bin` and registers User `PATH` cleanly (reversible via `--uninstall`).
4. **User-Space Scoop + Golden CLI Suite (`scripts/modules/01-cli-scoop.ps1`)**: Zero-UAC Scoop (automatically ensuring `main/git` before adding buckets on clean PCs) + `rg`, `fd`, `jq`, `fzf`, `bat`, `7z` + non-interactive pager guards.
5. **Millisecond Whole-PC Search (`scripts/modules/02-search-everything.ps1`)**: Installs or reuses existing Everything (including 1.5a) + `es` CLI; full NTFS USN service when elevated or zero-UAC folder indexing otherwise; `-Restore` removes autostart.
6. **OS & Git Friction Removal (`scripts/modules/03-os-unlock.ps1`)**: Idempotent UTF-8 profiles for PS 5.1 & PS 7 (with non-destructive `-Rollback` preserving user edits), Git `core.longpaths=true` & `core.quotepath=false`, CurrentUser `RemoteSigned` policy, plus inspectable `run-admin-unlock.ps1` (`-WhatIf` / `-Restore`).
7. **Optional MacBook Feel (`scripts/modules/04-mac-feel.ps1`)**: QuickLook (spacebar preview) + Microsoft PowerToys (skips redundant 300MB downloads if already installed); `-Restore` removes autostart.
8. **Universal Block-Zone Asset Map (`wloom zone`, `src/zone.rs`)**: Supports `adopt <existing-ROOT_MAP.md>`, safe `register-only` `init` (with optional `--map-dir`), or 7-zone `scaffold`, plus `find`, `tree`, and `audit`.
9. **Zero-Side-Effect Privacy Tightening (`scripts/modules/06-privacy-safe.ps1`)**: Optional HKCU ad-ID / suggestion tightening with snapshot & `-Restore`. Strictly never touches Firewall, networking, proxies, VPNs, RDP, or GPU drivers.
10. **Multi-Agent Rule Synchronizer (`wloom agent-sync`, `src/agent_sync.rs`)**: Manages `<!-- BEGIN:winloom -->` blocks (upgrading legacy markers automatically) across Claude, Gemini, Codex, DSH, Windsurf, Cursor, Cline, and Copilot — automatically protecting `Rulesync`-generated files and offering `--into-rulesync`.
11. **Anti-Leak Privacy Gate (`wloom privacy-gate`, `src/privacy_gate.rs`)**: Scans tracked files and git commit metadata for secrets, real user paths, LAN IPs, and personal emails; supports `--install-hook` for pre-commit protection.

---

## Verification

```powershell
cargo test
cargo build --release
.\target\release\wloom.exe privacy-gate --repo .
```

## Contributors

- **Koala-No** (Maintainer & WinLoom architecture)
- **Hanqing (汉卿)**
- **Gemini**
- **DeepSeek (肥鱼)**

License: [MIT](LICENSE)
