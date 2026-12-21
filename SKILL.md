---
name: better-ai-windows
description: Turn any Windows 10/11 PC into a MacBook-grade, Agent-native workstation. Guides any Coding Agent (Claude Code, Antigravity, Codex, Cursor, Windsurf, Cline, DSH) to inspect, upgrade, verify, and sync Windows environments safely with dry-run, backup, and rollback.
---

# Better AI Windows — Agent Setup Driver

Use this skill whenever a user asks you to upgrade, optimize, or configure their Windows 10/11 machine for AI Coding Agents using `better-ai-windows`.

> **v1.1 (Rust core)**: the helper CLIs are now a single native binary `baw.exe` (`doctor` / `zone` / `agent-sync` / `privacy-gate`) — **no Python required**. Commands below assume `baw` is on PATH; otherwise run `.\baw.exe <command>` from the repo root (or `target\release\baw.exe` after `cargo build --release`).

## Hard Safety Rules (NEVER VIOLATE)

1. **Ask before mutating**: Run the read-only check for the selected mode, then ask one short preference question before modifying the system.
2. **Never touch networking/firewall/drivers**: Never modify Windows Firewall, network adapters, proxies, VPNs, Remote Desktop (RDP), Clipboard history, or GPU/peripheral core services.
3. **Never bypass UAC**: Put elevated Windows settings in `%USERPROFILE%\.better-ai-windows\run-admin-unlock.ps1` for the user to inspect and run (preview with `-WhatIf`). Third-party installers can show their own UAC prompts. Leave those decisions to the user.
4. **Never overwrite user configs**: Use `baw agent-sync` with managed blocks and backups for directly managed rules. If Rulesync or another generator owns a file, work from the source rules instead. Never move existing user files without explicit consent (`baw zone` defaults to `register-only`).
5. **Single-drive safety**: On single-`C:` laptops, NEVER create folders in `C:\` root; route Scoop to `%USERPROFILE%\scoop` and zones to `%USERPROFILE%\AIWorkspace`.

---

## Choose a setup mode

Offer **Standard** for the original Scoop and Windows setup, or **Developer** to reuse an existing toolchain or install selected managers on a new PC. If the user already picked one, follow it directly. Keep these as separate runs even when the user wants both.

### Developer

1. Run `.\bootstrap.ps1 -Mode Developer` for a read-only plan. This path needs neither Rust nor Scoop. The default preview covers `uv,nvm,jvms,msys2,task`. Pass `-Tools` to narrow the list or include `git,rg,fd,jq,fzf,bat,7z`.
2. Show the detected paths and conflicts. Ask which missing tools to install. Leave existing runtimes in place and exclude any `[review]` items. Explain that WinGet installers may prompt for elevation. Never approve UAC on the user's behalf.
3. Preview the exact selection, e.g. `.\bootstrap.ps1 -Mode Developer -Tools uv,task`. After approval, repeat with `-Install`. Stop on failure. Recheck in a new terminal before claiming the tools are on PATH. Managers do not imply installed runtimes. Leave JDK initialization, compiler packages and version changes to separate choices.
4. For local rules, use `.\bootstrap.ps1 -Mode Developer -PrintRules`, optionally with `-RootMap <existing-file>`. This only prints a draft. Keep machine paths private, respect project lockfiles and use the user's existing rule manager. Stop here unless a separate Standard run was requested.

## Standard workflow

### Step 0: Runtime Pre-Check
Verify the `baw` CLI (Rust, zero runtime deps) is available. `bootstrap.ps1` looks for `baw.exe` (repo root → `target\release\baw.exe` → PATH) and builds it with `cargo build --release` when Rust is installed:
```powershell
powershell -ExecutionPolicy Bypass -File .\bootstrap.ps1 -DoctorOnly
```
If neither `baw.exe` nor Cargo is available, either download `baw.exe` from the GitHub Releases page and drop it at the repo root, or install Rust (rustup) first:
```powershell
winget install --id Rustlang.Rustup --scope user --accept-package-agreements --accept-source-agreements
```

### Step 1: Read-Only Environment Doctor
Capture the baseline snapshot:
```powershell
baw doctor --save-before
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
5. **Universal Block-Zone Asset Tree (`baw zone`)**:
   ```powershell
   baw zone init --mode register-only --install-shim "$env:USERPROFILE\.better-ai-windows\bin"
   baw zone audit
   ```
6. **Zero-Side-Effect HKCU Privacy Tightening (Optional)**:
   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts/modules/06-privacy-safe.ps1 -DryRun
   powershell -ExecutionPolicy Bypass -File scripts/modules/06-privacy-safe.ps1
   ```

### Step 4: Sync the selected coding agents
Skip this step unless the user chose `agent-sync`. Check which rule files are generated by Rulesync or other tools. If all targets are generated, use `.\bootstrap.ps1 -Mode Developer -PrintRules` to draft text for their source instead. For mixed setups, exclude every generated target from both preview and sync, e.g. `--exclude codex,claude`.

The default targets are `~/.claude/CLAUDE.md`, `~/.gemini/GEMINI.md`, `~/.codex/AGENTS.md`, and `~/.dsh/AGENTS.md`. Add `--workspace <path>` for Cursor or `--custom-file <path>` for other agents. Preview the target list with `--dry-run` first. For directly managed files only:
```powershell
baw agent-sync sync
```
*(To undo at any time: `baw agent-sync rollback --backup-id latest`; add `--hard-restore` to restore the pre-sync `.bak` snapshots instead of stripping only the managed block.)*

### Step 5: Verify & Generate Before/After Comparison Report
Run post-upgrade verification and write the comparison report:
```powershell
baw doctor --save-after --report "$env:USERPROFILE\Desktop\Better-AI-Windows-Report.md"
```
Report clearly what was **verified live** vs. what remains in `%USERPROFILE%\.better-ai-windows\run-admin-unlock.ps1` for the user to run once as Administrator (Developer Mode, Win32 Long Paths, Everything NTFS real-time service).

### Maintainers: anti-leak gate before publishing
```powershell
baw privacy-gate --repo .
```
