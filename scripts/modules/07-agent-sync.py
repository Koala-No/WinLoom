#!/usr/bin/env python3
"""Multi-Coding-Agent rule synchronizer with idempotent markers & one-click rollback."""
from __future__ import annotations

import argparse
import datetime as dt
import json
import re
import shutil
import sys
from pathlib import Path

BEGIN_MARKER = "<!-- BEGIN:better-ai-windows -->"
END_MARKER = "<!-- END:better-ai-windows -->"
REPO_ROOT = Path(__file__).resolve().parents[2]
TEMPLATE_PATH = REPO_ROOT / "templates" / "agent-snippet.md"
CANDIDATE_CLIS = ["zone", "es", "rg", "fd", "jq", "fzf", "bat", "7z", "uv", "gh", "scoop"]


def merge_managed_block(existing: str, block_body: str) -> str:
    eol = "\r\n" if ("\r\n" in existing) else "\n"
    clean_body = block_body.strip().replace("\r\n", "\n").replace("\n", eol)
    managed = f"{BEGIN_MARKER}{eol}{clean_body}{eol}{END_MARKER}"
    pattern = re.compile(
        re.escape(BEGIN_MARKER) + r"[\s\S]*?" + re.escape(END_MARKER),
        re.MULTILINE,
    )
    if pattern.search(existing):
        return pattern.sub(lambda _: managed, existing, count=1)

    if not existing:
        return managed + eol
    sep = eol if existing.endswith(("\n", "\r\n")) else (eol + eol)
    return f"{existing}{sep}{managed}{eol}"


def strip_managed_block(existing: str) -> tuple[str, bool]:
    pattern = re.compile(
        re.escape(BEGIN_MARKER) + r"[\s\S]*?" + re.escape(END_MARKER),
        re.MULTILINE,
    )
    match = pattern.search(existing)
    if not match:
        return existing, False

    eol = "\r\n" if ("\r\n" in existing) else "\n"
    before = existing[: match.start()]
    after = existing[match.end() :]

    # Remove the single separator newline(s) introduced when appending/inserting the managed block
    if before.endswith(eol + eol):
        before = before[: -len(eol)]
    elif before.endswith(eol) and not after.strip():
        before = before[: -len(eol)]

    if after.startswith(eol):
        after = after[len(eol) :]

    if before and after:
        if not before.endswith(eol):
            result = before + eol + after
        else:
            result = before + after
    elif before:
        result = before if before.endswith(eol) else (before + eol)
    else:
        result = after.lstrip("\r\n")

    return result, True


def detect_agent_targets(
    home_dir: Path,
    workspace_dir: Path | None = None,
    custom_files: list[Path] | None = None,
    exclude: list[str] | set[str] | None = None,
) -> list[dict]:
    excluded: set[str] = set()
    for item in exclude or []:
        for part in str(item).split(","):
            tok = part.strip().lower()
            if tok:
                excluded.add(tok)

    targets: list[dict] = []
    candidates = [
        ("claude", home_dir / ".claude", home_dir / ".claude" / "CLAUDE.md"),
        ("gemini", home_dir / ".gemini", home_dir / ".gemini" / "GEMINI.md"),
        ("codex", home_dir / ".codex", home_dir / ".codex" / "AGENTS.md"),
        ("dsh", home_dir / ".dsh", home_dir / ".dsh" / "AGENTS.md"),
    ]
    for name, marker_dir, rule_file in candidates:
        if name.lower() in excluded:
            continue
        if marker_dir.exists() or rule_file.exists():
            targets.append({"name": name, "path": str(rule_file)})

    if "cursor" not in excluded and workspace_dir and (workspace_dir / ".cursor").exists():
        targets.append(
            {
                "name": "cursor",
                "path": str(workspace_dir / ".cursor" / "rules" / "better-ai-windows.mdc"),
            }
        )

    for idx, cpath in enumerate(custom_files or [], start=1):
        cname = f"custom-{idx}"
        if cname not in excluded:
            targets.append({"name": cname, "path": str(Path(cpath).resolve())})

    return targets


def render_snippet(context: dict) -> str:
    tpl = TEMPLATE_PATH.read_text(encoding="utf-8")
    clis = ", ".join(f"`{c}`" for c in context.get("clis") or ["zone", "es", "rg", "fd", "jq", "fzf", "bat", "7z", "scoop"])
    return tpl.format(
        root_map=context.get("root_map") or "(not configured yet)",
        scoop_dir=context.get("scoop_dir") or r"%USERPROFILE%\scoop",
        clis=clis,
    )


def _read_exact_utf8(path: Path) -> str:
    with path.open("r", encoding="utf-8", newline="") as f:
        return f.read()


def _write_exact_utf8(path: Path, text: str) -> None:
    with path.open("w", encoding="utf-8", newline="") as f:
        f.write(text)


def sync_agents(
    targets: list[dict],
    context: dict,
    backup_root: Path,
    dry_run: bool = False,
) -> dict:
    snippet = render_snippet(context)
    stamp = dt.datetime.now().strftime("%Y%m%d-%H%M%S-%f")
    bdir = Path(backup_root) / stamp
    manifest_entries: list[dict] = []

    for idx, t in enumerate(targets):
        tpath = Path(t["path"])
        existed = tpath.is_file()
        old_content = _read_exact_utf8(tpath) if existed else ""
        new_content = merge_managed_block(old_content, snippet)

        backup_rel = ""
        if not dry_run:
            bdir.mkdir(parents=True, exist_ok=True)
            if existed:
                backup_rel = f"{idx:02d}-{t['name']}-{tpath.name}.bak"
                shutil.copy2(tpath, bdir / backup_rel)
            tpath.parent.mkdir(parents=True, exist_ok=True)
            _write_exact_utf8(tpath, new_content)

        manifest_entries.append(
            {
                "name": t["name"],
                "target": str(tpath),
                "existed": existed,
                "backup_file": backup_rel,
            }
        )

    if not dry_run and manifest_entries:
        bdir.mkdir(parents=True, exist_ok=True)
        (bdir / "manifest.json").write_text(
            json.dumps({"timestamp": stamp, "entries": manifest_entries}, indent=2, ensure_ascii=False) + "\n",
            encoding="utf-8",
        )

    return {
        "dry_run": dry_run,
        "backup_id": stamp if (not dry_run and manifest_entries) else "",
        "updated_count": len(manifest_entries),
        "targets": [e["target"] for e in manifest_entries],
    }


def rollback_sync(
    backup_root: Path,
    backup_id: str = "latest",
    hard_restore: bool = False,
) -> dict:
    backup_root = Path(backup_root).resolve()
    if not backup_root.is_dir():
        return {"restored_count": 0, "error": f"Backup root not found: {backup_root}"}

    if backup_id == "latest":
        dirs = sorted(
            [d for d in backup_root.iterdir() if d.is_dir() and (d / "manifest.json").is_file()],
            key=lambda p: p.name,
        )
        if not dirs:
            return {"restored_count": 0, "error": "No valid backup manifests found."}
        bdir = dirs[-1]
    else:
        if "/" in backup_id or "\\" in backup_id or ".." in backup_id or Path(backup_id).is_absolute():
            return {"restored_count": 0, "error": f"Invalid backup_id: {backup_id}"}
        bdir = (backup_root / backup_id).resolve()
        if bdir.parent != backup_root:
            return {"restored_count": 0, "error": f"Invalid backup_id outside backup root: {backup_id}"}

    mfile = bdir / "manifest.json"
    if not mfile.is_file():
        return {"restored_count": 0, "error": f"Manifest missing: {mfile}"}

    data = json.loads(mfile.read_text(encoding="utf-8-sig"))
    restored = 0
    for entry in data.get("entries", []):
        tpath = Path(entry["target"])
        if hard_restore:
            if entry.get("existed"):
                bak = bdir / entry["backup_file"]
                if bak.is_file():
                    tpath.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copy2(bak, tpath)
                    restored += 1
            else:
                if tpath.is_file():
                    tpath.unlink()
                    restored += 1
            continue

        # Default non-destructive rollback: strip only the managed block so any post-sync user edits survive
        if not tpath.is_file():
            continue
        current = _read_exact_utf8(tpath)
        stripped, found = strip_managed_block(current)
        if not found:
            continue
        if not stripped.strip() and not entry.get("existed"):
            tpath.unlink()
        else:
            _write_exact_utf8(tpath, stripped)
        restored += 1

    return {"backup_id": bdir.name, "restored_count": restored, "mode": "hard-restore" if hard_restore else "strip-block"}


def _load_state_cfg(state_dir: Path) -> dict:
    cfg_file = state_dir / "config.json"
    if not cfg_file.is_file():
        return {}
    try:
        return json.loads(cfg_file.read_text(encoding="utf-8-sig"))
    except (OSError, json.JSONDecodeError):
        return {}


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Sync Better AI Windows environment rules across Coding Agents.")
    parser.add_argument("--state-dir", default="", help="State directory containing config.json.")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_sync = sub.add_parser("sync", help="Inject or update managed block across detected agents.")
    p_sync.add_argument("--root-map", default="")
    p_sync.add_argument("--scoop-dir", default="")
    p_sync.add_argument("--workspace", default="")
    p_sync.add_argument("--custom-file", action="append", default=[])
    p_sync.add_argument("--exclude", action="append", default=[], help="Agent name(s) to skip (e.g. --exclude gemini).")
    p_sync.add_argument("--backup-root", default="")
    p_sync.add_argument("--dry-run", action="store_true")

    p_rb = sub.add_parser("rollback", help="Remove managed block (or restore backup with --hard-restore).")
    p_rb.add_argument("--backup-id", default="latest")
    p_rb.add_argument("--backup-root", default="")
    p_rb.add_argument(
        "--hard-restore",
        action="store_true",
        help="Overwrite target files directly from pre-sync .bak snapshots instead of stripping only the managed block.",
    )

    args = parser.parse_args(argv)
    state_dir = Path(args.state_dir).resolve() if args.state_dir else (Path.home() / ".better-ai-windows")
    broot = Path(args.backup_root) if args.backup_root else (state_dir / "backups" / "agent-sync")

    if args.cmd == "sync":
        cfg = _load_state_cfg(state_dir)
        ws = Path(args.workspace).resolve() if args.workspace else None
        customs = [Path(c) for c in args.custom_file]
        targets = detect_agent_targets(Path.home(), workspace_dir=ws, custom_files=customs, exclude=args.exclude)
        installed_clis = [c for c in CANDIDATE_CLIS if shutil.which(c)]
        ctx = {
            "root_map": args.root_map or cfg.get("root_map", ""),
            "scoop_dir": args.scoop_dir or cfg.get("scoop_dir", ""),
            "clis": installed_clis or CANDIDATE_CLIS,
        }
        res = sync_agents(targets, ctx, broot, dry_run=args.dry_run)
        print(json.dumps(res, indent=2, ensure_ascii=False))
        return 0

    if args.cmd == "rollback":
        res = rollback_sync(broot, backup_id=args.backup_id, hard_restore=args.hard_restore)
        print(json.dumps(res, indent=2, ensure_ascii=False))
        return 0 if not res.get("error") else 1

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
