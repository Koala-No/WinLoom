#!/usr/bin/env python3
"""Universal Block-Zone Asset Tree CLI (zone) for Better AI Windows.

Supports both single-C-drive laptops (rooted safely under %USERPROFILE%\\AIWorkspace)
and multi-drive desktops (hot/cold tier split with Disk = Truth).
"""
from __future__ import annotations

import argparse
import ctypes
import datetime as dt
import json
import os
import shutil
import string
import sys
from pathlib import Path

STANDARD_ZONES = [
    ("00_INBOX", "hot", "Downloads, drops, and temporary staging"),
    ("10_AI_ZONES", "hot", "AI master asset map (ROOT_MAP.md, asset-tree.json) and agent hubs"),
    ("20_PROJECTS", "hot", "Active coding projects and repositories"),
    ("30_MEDIA", "hot", "Photography, video editing, and visual assets"),
    ("50_APPS", "hot", "Portable tools and Scoop user-space apps"),
    ("60_GAMES", "hot", "Active game libraries and launchers"),
    ("90_ARCHIVE", "cold", "Canonical backups (Bak) and reusable retired quarantine"),
]

SYSTEM_IGNORE = {
    "$recycle.bin",
    "system volume information",
    "windows",
    "program files",
    "program files (x86)",
    "programdata",
    "recovery",
    "perflogs",
    "msocache",
    "config.msi",
    "users",
}


def detect_fixed_drives() -> list[str]:
    drives: list[str] = []
    if os.name == "nt":
        mask = ctypes.windll.kernel32.GetLogicalDrives()
        for idx, letter in enumerate(string.ascii_uppercase):
            if mask & (1 << idx):
                root = f"{letter}:\\"
                if ctypes.windll.kernel32.GetDriveTypeW(root) == 3:  # DRIVE_FIXED
                    drives.append(letter)
    return drives or ["C"]


def resolve_default_roots(drives: list[str], home_dir: Path) -> tuple[Path, Path]:
    clean = [d.strip().rstrip(":\\").upper() for d in drives if d.strip()]
    non_c = [d for d in clean if d != "C"]
    if not non_c:
        ws = home_dir / "AIWorkspace"
        return ws, ws
    hot = Path(f"{non_c[0]}:\\")
    cold = Path(f"{non_c[1]}:\\") if len(non_c) >= 2 else hot
    return hot, cold


def is_reparse_point(path: Path) -> bool:
    if path.is_symlink():
        return True
    if os.name == "nt":
        try:
            st = os.lstat(path)
            attrs = getattr(st, "st_file_attributes", 0)
            return bool(attrs & 0x0400)  # FILE_ATTRIBUTE_REPARSE_POINT (includes NTFS Junctions)
        except OSError:
            return False
    return False


def _save_state_config(state_dir: Path, updates: dict) -> None:
    state_dir.mkdir(parents=True, exist_ok=True)
    cfg_path = state_dir / "config.json"
    cfg: dict = {}
    if cfg_path.is_file():
        try:
            cfg = json.loads(cfg_path.read_text(encoding="utf-8-sig"))
        except (OSError, json.JSONDecodeError):
            cfg = {}
    cfg.update(updates)
    cfg_path.write_text(json.dumps(cfg, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def _render_zone_card(zone: dict) -> str:
    lines = [
        f"# {zone['id']} — {zone['purpose']}",
        "",
        f"- **Tier**: `{zone['tier']}`",
        f"- **Canonical Root**: `{zone['zone_root']}`",
        "",
        "## Registered Entries",
        "",
    ]
    entries = zone.get("entries", [])
    if not entries:
        lines.append("*(Empty zone — ready for assets)*")
    else:
        for e in entries:
            lines.append(f"- **{e['name']}** (`{e['canonical_path']}`) — {e.get('real_identity', '')}")
    lines.append("")
    return "\n".join(lines)


def _render_root_map(data: dict) -> str:
    lines = [
        "# Whole-PC Block-Zone Asset Map (ROOT_MAP)",
        "",
        f"- **Updated**: `{data.get('updated', '')}`",
        f"- **Principle**: **Disk = Truth** — every asset points to its single physical canonical path.",
        "",
        "## Zones",
        "",
        "| Zone | Tier | Canonical Root | Purpose |",
        "|---|---|---|---|",
    ]
    for z in data.get("zones", []):
        lines.append(f"| `{z['id']}` | `{z['tier']}` | `{z['zone_root']}` | {z['purpose']} |")
    lines.append("")
    return "\n".join(lines)


def generate_cards(manifest_path: Path) -> list[Path]:
    data = json.loads(manifest_path.read_text(encoding="utf-8-sig"))
    written: list[Path] = []
    root_map = manifest_path.parent / "ROOT_MAP.md"
    root_map.write_text(_render_root_map(data), encoding="utf-8")
    written.append(root_map)

    for z in data.get("zones", []):
        zroot = Path(z["zone_root"])
        if zroot.is_dir():
            card = zroot / "_ZONE.md"
            card.write_text(_render_zone_card(z), encoding="utf-8")
            written.append(card)
    return written


def init_zones(
    hot_root: Path,
    cold_root: Path,
    mode: str = "register-only",
    dry_run: bool = False,
    state_dir: Path | None = None,
) -> dict:
    hot_root = Path(hot_root).resolve()
    cold_root = Path(cold_root).resolve()
    ai_zone_dir = hot_root / "10_AI_ZONES"
    manifest_path = ai_zone_dir / "asset-tree.json"

    zones: list[dict] = []
    managed_roots = sorted({str(hot_root), str(cold_root)})

    if mode == "scaffold":
        for zid, tier, purpose in STANDARD_ZONES:
            base = hot_root if tier == "hot" else cold_root
            zpath = base / zid
            entries = []
            if zid == "10_AI_ZONES":
                entries.extend(
                    [
                        {
                            "name": "ROOT_MAP.md",
                            "real_identity": "Master asset map for humans and AI agents",
                            "canonical_path": str(zpath / "ROOT_MAP.md"),
                            "tags": ["map", "index", "root"],
                        },
                        {
                            "name": "asset-tree.json",
                            "real_identity": "Machine-readable asset manifest (SSOT)",
                            "canonical_path": str(zpath / "asset-tree.json"),
                            "tags": ["json", "manifest", "ssot"],
                        },
                    ]
                )
            elif zid == "90_ARCHIVE":
                entries.extend(
                    [
                        {
                            "name": "Bak",
                            "real_identity": "Canonical backup warehouse",
                            "canonical_path": str(zpath / "Bak"),
                            "tags": ["bak", "backup", "archive"],
                        },
                        {
                            "name": "quarantine",
                            "real_identity": "Reusable retired projects quarantine",
                            "canonical_path": str(zpath / "quarantine"),
                            "tags": ["quarantine", "retired", "archive"],
                        },
                    ]
                )
            zones.append(
                {
                    "id": zid,
                    "tier": tier,
                    "zone_root": str(zpath),
                    "purpose": purpose,
                    "entries": entries,
                }
            )

        if not dry_run:
            for z in zones:
                Path(z["zone_root"]).mkdir(parents=True, exist_ok=True)
            (cold_root / "90_ARCHIVE" / "Bak").mkdir(parents=True, exist_ok=True)
            (cold_root / "90_ARCHIVE" / "quarantine").mkdir(parents=True, exist_ok=True)
    else:
        existing_entries = []
        seen_paths: set[str] = set()
        for root_str in managed_roots:
            rdir = Path(root_str)
            if not rdir.is_dir():
                continue
            for child in sorted(rdir.iterdir(), key=lambda p: p.name.lower()):
                if child.name.lower() in SYSTEM_IGNORE or child.name == "10_AI_ZONES" or child.name.startswith("."):
                    continue
                if child.is_dir():
                    key = str(child).lower()
                    if key in seen_paths:
                        continue
                    seen_paths.add(key)
                    existing_entries.append(
                        {
                            "name": child.name,
                            "real_identity": f"Registered existing directory ({child.name})",
                            "canonical_path": str(child),
                            "tags": [child.name.lower()],
                        }
                    )
        zones.append(
            {
                "id": "10_AI_ZONES",
                "tier": "hot",
                "zone_root": str(ai_zone_dir),
                "purpose": "AI master asset map and registered directories (zero-move register-only mode)",
                "entries": existing_entries,
            }
        )

    manifest = {
        "schema_version": "1.0",
        "updated": dt.date.today().isoformat(),
        "mode": mode,
        "managed_roots": managed_roots,
        "compat_aliases": [],
        "zones": zones,
    }

    if not dry_run:
        ai_zone_dir.mkdir(parents=True, exist_ok=True)
        if manifest_path.is_file():
            stamp = dt.datetime.now().strftime("%Y%m%d-%H%M%S-%f")
            shutil.copy2(manifest_path, ai_zone_dir / f"asset-tree.json.{stamp}.bak")
        manifest_path.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        generate_cards(manifest_path)
        if state_dir is not None:
            _save_state_config(
                Path(state_dir),
                {
                    "root_map": str(ai_zone_dir / "ROOT_MAP.md"),
                    "manifest_path": str(manifest_path),
                    "hot_root": str(hot_root),
                    "cold_root": str(cold_root),
                },
            )

    return {
        "dry_run": dry_run,
        "mode": mode,
        "manifest_path": str(manifest_path),
        "root_map": str(ai_zone_dir / "ROOT_MAP.md"),
        "zone_count": len(zones),
    }


def find_entries(manifest_path: Path, query: str) -> list[dict]:
    data = json.loads(manifest_path.read_text(encoding="utf-8-sig"))
    q = query.strip().lower()
    hits: list[dict] = []
    for z in data.get("zones", []):
        if q in z["id"].lower() or q in z.get("purpose", "").lower():
            hits.append(
                {
                    "zone": z["id"],
                    "name": z["id"],
                    "canonical_path": z["zone_root"],
                    "real_identity": z.get("purpose", ""),
                }
            )
        for e in z.get("entries", []):
            hay = " ".join(
                [
                    e.get("name", ""),
                    e.get("real_identity", ""),
                    e.get("canonical_path", ""),
                    " ".join(e.get("tags", [])),
                ]
            ).lower()
            if q in hay:
                hits.append({"zone": z["id"], **e})
    return hits


def audit_manifest(manifest_path: Path) -> dict:
    data = json.loads(manifest_path.read_text(encoding="utf-8-sig"))
    issues: list[str] = []
    known_paths: set[str] = set()

    for z in data.get("zones", []):
        zroot = Path(z["zone_root"])
        known_paths.add(str(zroot).lower())
        if not zroot.exists():
            issues.append(f"Missing zone root: {zroot}")
        for e in z.get("entries", []):
            cpath = Path(e["canonical_path"])
            known_paths.add(str(cpath).lower())
            if e.get("ai_forbidden"):
                issues.append(f"Forbidden alias exposed as canonical entry: {cpath}")
            if not cpath.exists():
                issues.append(f"Missing canonical path: {cpath}")

    for root_str in data.get("managed_roots", []):
        rpath = Path(root_str)
        if not rpath.is_dir():
            continue
        for child in rpath.iterdir():
            if not child.is_dir():
                continue
            low_name = child.name.lower()
            if low_name in SYSTEM_IGNORE or low_name.startswith("."):
                continue
            if is_reparse_point(child):
                try:
                    target = child.resolve(strict=True)
                    if target.drive.lower() != child.drive.lower():
                        issues.append(f"Cross-drive symlink/junction detected: {child} -> {target}")
                except OSError:
                    issues.append(f"Dangling symlink/junction detected: {child}")
            if str(child).lower() not in known_paths:
                issues.append(f"Unregistered top-level directory: {child}")

    return {"ok": len(issues) == 0, "issues": issues}


def install_zone_shim(shim_dir: Path, script_path: Path, manifest_path: Path) -> Path:
    shim_dir.mkdir(parents=True, exist_ok=True)
    cmd = shim_dir / "zone.cmd"
    py_exe = sys.executable or "python"
    cmd.write_text(
        f'@echo off\r\nchcp 65001 >nul\r\n"{py_exe}" "{script_path}" --manifest "{manifest_path}" %*\r\n',
        encoding="utf-8",
    )
    return cmd


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Universal Block-Zone Asset Tree CLI.")
    parser.add_argument("--manifest", default="", help="Path to asset-tree.json.")
    parser.add_argument("--state-dir", default="", help="State directory for config.json.")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_init = sub.add_parser("init", help="Initialize zone tree.")
    p_init.add_argument("--hot-root", default="")
    p_init.add_argument("--cold-root", default="")
    p_init.add_argument("--mode", choices=["register-only", "scaffold"], default="register-only")
    p_init.add_argument("--dry-run", action="store_true")
    p_init.add_argument("--install-shim", default="")

    sub.add_parser("tree", help="Print all zones and registered entries.")
    p_find = sub.add_parser("find", help="Search asset tree by keyword.")
    p_find.add_argument("query")
    sub.add_parser("cards", help="Regenerate ROOT_MAP.md and _ZONE.md cards.")
    sub.add_parser("audit", help="Audit registered paths, stray dirs, and symlinks.")

    args = parser.parse_args(argv)
    state_dir = Path(args.state_dir).resolve() if args.state_dir else (Path.home() / ".better-ai-windows")

    if args.cmd == "init":
        hot, cold = resolve_default_roots(detect_fixed_drives(), Path.home())
        hot_root = Path(args.hot_root) if args.hot_root else hot
        cold_root = Path(args.cold_root) if args.cold_root else cold
        res = init_zones(hot_root, cold_root, mode=args.mode, dry_run=args.dry_run, state_dir=state_dir)
        if args.install_shim and not args.dry_run:
            shim = install_zone_shim(Path(args.install_shim), Path(__file__).resolve(), Path(res["manifest_path"]))
            res["shim"] = str(shim)
        print(json.dumps(res, indent=2, ensure_ascii=False))
        return 0

    manifest = Path(args.manifest) if args.manifest else None
    if manifest is None:
        cfg_file = state_dir / "config.json"
        if cfg_file.is_file():
            try:
                cfg = json.loads(cfg_file.read_text(encoding="utf-8-sig"))
                if cfg.get("manifest_path"):
                    manifest = Path(cfg["manifest_path"])
            except (OSError, json.JSONDecodeError):
                pass
    if manifest is None:
        manifest = Path.home() / "AIWorkspace" / "10_AI_ZONES" / "asset-tree.json"

    if not manifest.is_file():
        print(f"[ERR] Manifest not found: {manifest}", file=sys.stderr)
        return 1

    if args.cmd == "tree":
        data = json.loads(manifest.read_text(encoding="utf-8-sig"))
        for z in data.get("zones", []):
            print(f"[{z['id']}] ({z['tier']}) {z['zone_root']}")
            for e in z.get("entries", []):
                print(f"  - {e['name']}: {e['canonical_path']}")
        return 0

    if args.cmd == "find":
        hits = find_entries(manifest, args.query)
        for h in hits:
            print(f"[{h['zone']}] {h['name']} -> {h['canonical_path']}")
        return 0

    if args.cmd == "cards":
        written = generate_cards(manifest)
        print(f"[OK] Regenerated {len(written)} markdown card(s).")
        return 0

    if args.cmd == "audit":
        res = audit_manifest(manifest)
        if res["ok"]:
            print("[OK] Zone audit passed: 0 issues.")
            return 0
        print(f"[WARN] Zone audit found {len(res['issues'])} issue(s):")
        for item in res["issues"]:
            print(f"  - {item}")
        return 1

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
