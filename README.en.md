# Better AI Windows

[![Platform: Windows 10/11](https://img.shields.io/badge/Platform-Windows%2010%2F11-0078D6.svg)](SKILL.md)
[![Agent-First](https://img.shields.io/badge/Agent--First-Skill%20%2B%20Modules-7C3AED.svg)](SKILL.md)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

> **Turn any Windows 10/11 PC into a MacBook-grade, Agent-native workstation in one conversation.**  
> **Works across**: Claude Code · Antigravity · OpenAI Codex · Cursor · Windsurf · Cline · DeepSeek Harness (DSH)  
> [简体中文 README](README.md)

---

## One-Sentence Quickstart (Agent-First)

Hand this prompt to **any AI Coding Agent** running on your Windows PC:

```text
Clone and read SKILL.md from https://github.com/ziqingziqing/better-ai-windows.
First run a read-only doctor check on my Windows PC, ask my preferences, and then upgrade my machine step by step.
```

Or run the read-only doctor check directly from PowerShell:

```powershell
git clone https://github.com/ziqingziqing/better-ai-windows.git
cd better-ai-windows
powershell -ExecutionPolicy Bypass -File .\bootstrap.ps1 -DoctorOnly
```

---

## What It Upgrades

1. **Environment Doctor & Before/After Report (`scripts/doctor.py`)**: Captures `before.json` / `after.json` snapshots and renders a clean Markdown upgrade comparison report.
2. **User-Space Homebrew + Golden CLI Suite (`scripts/modules/01-cli-scoop.ps1`)**: Zero-UAC Scoop + `rg`, `fd`, `jq`, `fzf`, `bat`, `7z` + non-interactive pager guards (`GIT_PAGER=cat`, `BAT_PAGING=never`).
3. **Millisecond Whole-PC Search (`scripts/modules/02-search-everything.ps1`)**: Everything + `es` CLI (`mdfind` for Windows) — uses full NTFS real-time service when elevated or falls back to zero-UAC folder indexing; `-Restore` removes its autostart entry.
4. **OS Friction Removal (`scripts/modules/03-os-unlock.ps1`)**: Idempotent UTF-8 profiles for both PowerShell 5.1 & PowerShell 7 (with `-Rollback`), plus an inspectable `run-admin-unlock.ps1` (`-WhatIf` / `-Restore`) for Developer Mode, Win32 Long Paths, and the Everything NTFS service.
5. **Optional MacBook Feel (`scripts/modules/04-mac-feel.ps1`)**: Zero-DLL-patching QuickLook (spacebar preview) + Microsoft PowerToys (`winget --scope user`); `-Restore` removes its autostart entry.
6. **Universal Block-Zone Asset Tree (`scripts/modules/05-zone-tree.py`)**: Disk = Truth asset map (`ROOT_MAP.md` + `asset-tree.json` + `zone` CLI), safe `register-only` default, single-`C:`-drive aware (`%USERPROFILE%\AIWorkspace`).
7. **Zero-Side-Effect Privacy Tightening (`scripts/modules/06-privacy-safe.ps1`)**: Optional ad-ID / telemetry tightening with snapshot & `-Restore`. Strictly never touches Firewall, networking, proxies, VPNs, RDP, or GPU drivers.
8. **Multi-Agent Rule Synchronizer (`scripts/modules/07-agent-sync.py`)**: Safely injects an idempotent marked block (`<!-- BEGIN:better-ai-windows -->`) into `CLAUDE.md`, `GEMINI.md`, `AGENTS.md`, `~/.dsh/AGENTS.md` (DeepSeek Harness), and `.cursor/rules/` with automatic backups and one-click `rollback`.
9. **Anti-Leak Privacy Gate (`scripts/privacy-gate.py`)**: Scans files and git commit metadata to prevent secrets, real user paths, LAN IPs, or personal emails from ever reaching public repositories.

---

## Verification

```powershell
pytest tests -v
python scripts/privacy-gate.py --repo .
```

GitHub Actions is enabled via `.github/workflows/ci.yml`: every push / PR runs the full `pytest` suite, the anti-leak `privacy-gate.py`, and a read-only `bootstrap.ps1 -DoctorOnly` smoke check on Windows.

## Contributors

- **Hanqing (汉卿)**
- **Gemini**
- **DeepSeek (肥鱼)**

License: [MIT](LICENSE)
