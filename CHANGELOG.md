# Changelog

## v1.1.0 — 2026-12-19

**Rust core — no Python required.**

### Added
- `baw.exe` — single native Rust CLI replacing the four Python helper scripts:
  - `baw doctor` — read-only environment doctor, JSON snapshot, before/after Markdown report (`src/doctor.rs`)
  - `baw zone` — universal block-zone asset tree: `init` (`register-only` / `scaffold`), `tree`, `find`, `cards`, `audit`, `--install-shim` (`src/zone.rs`)
  - `baw agent-sync` — idempotent multi-agent rule sync with backups, non-destructive rollback / `--hard-restore` (`src/agent_sync.rs`)
  - `baw privacy-gate` — dual-layer anti-leak gate over tracked files and git metadata (`src/privacy_gate.rs`)
- 17 Rust unit tests + 5 integration tests (`tests/cli_smoke.rs`: version, real-repo privacy gate, PowerShell BOM integrity, docs/version consistency, doctor JSON shape).
- GitHub Release asset `baw-x86_64-pc-windows-gnu.zip` (and raw `baw.exe`).

### Changed
- `bootstrap.ps1` no longer looks for Python: it resolves `baw.exe` (repo root → `target\release` → PATH), or builds it with `cargo build --release` when Rust is installed.
- `SKILL.md`, `README.md`, `README.en.md`, `CONTRIBUTING.md`, `templates/agent-snippet.md` now document the `baw <command>` workflow (instead of `python scripts/*.py`).
- CI runs `cargo test` + `cargo build --release` + `baw privacy-gate` + read-only `bootstrap.ps1 -DoctorOnly`.
- `.claude-plugin/plugin.json` → `1.1.0`.

### Removed
- `scripts/doctor.py`, `scripts/privacy-gate.py`, `scripts/modules/05-zone-tree.py`, `scripts/modules/07-agent-sync.py` and the pytest suite (replaced by Rust code + tests).

### Kept
- The six PowerShell modules (01–04, 06) that actually change Windows (Scoop/CLI, Everything, OS unlock, QuickLook/PowerToys, HKCU privacy) are unchanged, UTF-8 BOM, PS 5.1 & 7 compatible, still dry-run/rollback aware.

## v1.0.0 — 2026-12-18

Initial public release: Skill-First + 7 deterministic modules (doctor / cli-scoop / search-everything / os-unlock / mac-feel / zone-tree / privacy-safe / agent-sync / privacy-gate), Python + PowerShell, pytest suite, CI, privacy gate.
