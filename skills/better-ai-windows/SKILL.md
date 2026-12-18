---
name: better-ai-windows
description: Turn any Windows 10/11 PC into a MacBook-grade, Agent-native workstation. Guides any Coding Agent (Claude Code, Antigravity, Codex, Cursor, Windsurf, Cline, DSH) to inspect, upgrade, verify, and sync Windows environments safely with dry-run, backup, and rollback.
---

# Better AI Windows — Agent Setup Driver

Use this skill whenever a user asks you to upgrade, optimize, or configure their Windows 10/11 machine for AI Coding Agents using `better-ai-windows`.

## Hard Safety Rules (NEVER VIOLATE)

1. **Ask before mutating**: Always run Step 1 (`doctor.py`) read-only first, then ask one short preference confirmation before modifying the system.
2. **Never touch networking/firewall/drivers**: Never modify Windows Firewall, network adapters, proxies, VPNs, Remote Desktop (RDP), Clipboard history, or GPU/peripheral core services.
3. **Never bypass UAC**: Run zero-UAC user-space modules directly. Aggregate elevated steps into `%USERPROFILE%\.better-ai-windows\run-admin-unlock.ps1` and let the user run it as Administrator (or preview with `-WhatIf`).
4. **Never overwrite user configs**: Always use `07-agent-sync.py` (idempotent `<!-- BEGIN:better-ai-windows -->` markers + automatic backup + `rollback`). Never move existing user files without explicit consent (`05-zone-tree.py` defaults to `register-only`).
5. **Single-drive safety**: On single-`C:` laptops, NEVER create folders in `C:\` root; route Scoop to `%USERPROFILE%\scoop` and zones to `%USERPROFILE%\AIWorkspace`.

---

## 6-Step Execution Workflow

### Step 0: Runtime Pre-Check
Verify real Python 3 is installed (ignoring the Microsoft Store stub under `WindowsApps\python.exe`):
```powershell
powershell -ExecutionPolicy Bypass -File .\bootstrap.ps1 -DoctorOnly
```
If real Python 3 is missing, ask the user before running:
```powershell
winget install --id Python.Python.3.12 --scope user --accept-package-agreements --accept-source-agreements
```

### Step 1: Read-Only Environment Doctor
Capture the baseline snapshot:
```powershell
python scripts/doctor.py --save-before
```
Summarize the detected gaps (OS flags, missing CLIs, drives, installed Coding Agents) concisely to the user.

### Step 2: Confirm User Preferences (1 Short Question)
Ask the user to confirm:
1. **Modules to enable** (default recommended: `cli`, `search`, `os-unlock`, `mac-feel`, `zones`, `agent-sync`; `privacy` optional).
2. **Target drive / directory** for Scoop and Block-Zone tree (auto-suggest non-`C:` data drive if present, or `%USERPROFILE%` on single-drive PCs).
3. **Zone mode**: `register-only` (default, zero file movement) or `scaffold` (create empty standard numbered zone folders).

### Step 3: Preview (`-DryRun`) & Execute Selected Modules
Preview first when appropriate, then run user-approved modules in order:

1. **Scoop + Golden CLI Suite** (`rg`, `fd`, `jq`, `fzf`, `bat`, `7z` + UTF-8/no-pager env vars):
   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts/modules/01-cli-scoop.ps1 -DryRun
   powershell -ExecutionPolicy Bypass -File scripts/modules/01-cli-scoop.ps1
   ```
2. **Everything + `es` Whole-PC Millisecond Search**:
   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts/modules/02-search-everything.ps1 -Autostart
   ```
   *(Add `-Restore` to remove the `Everything_BetterAIWin` autostart Run value; the installed app stays intact. Preview with `-Restore -DryRun`.)*
3. **OS Unlock (PS 5.1 & PS 7 UTF-8 Profiles + Elevated Unlock Script)**:
   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts/modules/03-os-unlock.ps1
   ```
   *(Pass `-IncludePrivacyHklm` only if the user opted into HKLM privacy tightening.)*
4. **MacBook Feel (Optional: QuickLook + PowerToys user-scope)**:
   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts/modules/04-mac-feel.ps1 -AutostartQuickLook
   ```
   *(Add `-Restore` to remove the `QuickLook_BetterAIWin` autostart Run value; installed apps stay intact.)*
5. **Universal Block-Zone Asset Tree (`zone` CLI)**:
   ```powershell
   python scripts/modules/05-zone-tree.py init --mode register-only --install-shim "$env:USERPROFILE\.better-ai-windows\bin"
   python scripts/modules/05-zone-tree.py audit
   ```
6. **Zero-Side-Effect HKCU Privacy Tightening (Optional)**:
   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts/modules/06-privacy-safe.ps1 -DryRun
   powershell -ExecutionPolicy Bypass -File scripts/modules/06-privacy-safe.ps1
   ```

### Step 4: Sync Across All Installed Coding Agents
Automatically detect and inject the managed block into `~/.claude/CLAUDE.md`, `~/.gemini/GEMINI.md`, `~/.codex/AGENTS.md`, and `~/.dsh/AGENTS.md` (DeepSeek Harness; add `--workspace <path>` for Cursor or `--custom-file <path>` for Cline/Windsurf/other agents; `--root-map` and `--scoop-dir` automatically fall back to `config.json`):
```powershell
python scripts/modules/07-agent-sync.py sync
```
*(To undo at any time: `python scripts/modules/07-agent-sync.py rollback --backup-id latest`.)*

### Step 5: Verify & Generate Before/After Comparison Report
Run post-upgrade verification and write the comparison report:
```powershell
python scripts/doctor.py --save-after --report "$env:USERPROFILE\Desktop\Better-AI-Windows-Report.md"
```
Report clearly what was **verified live** vs. what remains in `%USERPROFILE%\.better-ai-windows\run-admin-unlock.ps1` for the user to run once as Administrator (Developer Mode, Win32 Long Paths, Everything NTFS real-time service).
