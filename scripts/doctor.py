#!/usr/bin/env python3
"""Read-only environment doctor & before/after comparison report generator."""
from __future__ import annotations

import argparse
import ctypes
import datetime as dt
import json
import os
import platform
import shutil
import string
import subprocess
import sys
from pathlib import Path

try:
    import winreg
except ImportError:  # pragma: no cover
    winreg = None

GOLDEN_CLIS = ["scoop", "es", "rg", "fd", "jq", "fzf", "bat", "7z", "uv", "gh", "pwsh", "git", "zone"]


def is_store_python_stub(path: str) -> bool:
    norm = str(path or "").replace("/", "\\").lower()
    return "\\microsoft\\windowsapps\\python" in norm


def _read_reg_value(hive, subkey: str, name: str, default=None):
    if winreg is None:
        return default
    try:
        with winreg.OpenKey(hive, subkey) as k:
            val, _ = winreg.QueryValueEx(k, name)
            return val
    except OSError:
        return default


def _detect_drives() -> list[dict]:
    drives: list[dict] = []
    if os.name == "nt":
        mask = ctypes.windll.kernel32.GetLogicalDrives()
        for idx, letter in enumerate(string.ascii_uppercase):
            if mask & (1 << idx):
                root = f"{letter}:\\"
                dtype = ctypes.windll.kernel32.GetDriveTypeW(root)
                if dtype != 3:  # DRIVE_FIXED
                    continue
                try:
                    usage = shutil.disk_usage(root)
                    drives.append(
                        {
                            "letter": letter,
                            "total_gb": round(usage.total / (1024**3), 1),
                            "free_gb": round(usage.free / (1024**3), 1),
                        }
                    )
                except OSError:
                    pass
    if not drives:
        usage = shutil.disk_usage(Path.home())
        drives.append(
            {
                "letter": "C",
                "total_gb": round(usage.total / (1024**3), 1),
                "free_gb": round(usage.free / (1024**3), 1),
            }
        )
    return drives


def _detect_installed_apps() -> dict[str, bool]:
    hits = {"everything": False, "quicklook": False, "powertoys": False}
    if winreg is not None:
        uninstall_paths = [
            (winreg.HKEY_LOCAL_MACHINE, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
            (winreg.HKEY_LOCAL_MACHINE, r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
            (winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
        ]
        for hive, base in uninstall_paths:
            try:
                with winreg.OpenKey(hive, base) as root:
                    count = winreg.QueryInfoKey(root)[0]
                    for i in range(count):
                        try:
                            sub_name = winreg.EnumKey(root, i)
                            with winreg.OpenKey(root, sub_name) as sub:
                                dname, _ = winreg.QueryValueEx(sub, "DisplayName")
                                low = str(dname).lower()
                                for app in hits:
                                    if app in low:
                                        hits[app] = True
                        except OSError:
                            continue
            except OSError:
                continue

    scoop_root = Path(os.environ.get("SCOOP") or (Path.home() / "scoop"))
    for app in ("everything", "quicklook"):
        if (scoop_root / "apps" / app / "current").exists():
            hits[app] = True
    if shutil.which("es") or shutil.which("Everything"):
        hits["everything"] = True
    return hits


def probe_everything_ipc(timeout: float = 2.0) -> dict:
    """Actively probe `es -get-result-count` to avoid false-positive ON when Everything IPC is unreachable."""
    es_path = shutil.which("es")
    if not es_path:
        return {
            "installed": False,
            "ipc_ready": False,
            "indexed_count": None,
            "status": "missing",
            "hint": "",
        }
    try:
        res = subprocess.run(
            [es_path, "-get-result-count"],
            capture_output=True,
            text=True,
            timeout=timeout,
        )
    except (OSError, subprocess.TimeoutExpired):
        return {
            "installed": True,
            "ipc_ready": False,
            "indexed_count": None,
            "status": "ipc_not_ready",
            "hint": "es IPC probe timed out or failed; ensure Everything tray client is running.",
        }

    out = (res.stdout or "").strip()
    if res.returncode == 0 and out.isdigit():
        return {
            "installed": True,
            "ipc_ready": True,
            "indexed_count": int(out),
            "status": "ready",
            "hint": "",
        }
    return {
        "installed": True,
        "ipc_ready": False,
        "indexed_count": None,
        "status": "ipc_not_ready",
        "hint": "Everything IPC not ready (start Everything tray client or configure -instance for Everything 1.5).",
    }


def _detect_agents(home: Path) -> dict[str, bool]:
    return {
        "claude": (home / ".claude").exists(),
        "gemini": (home / ".gemini").exists(),
        "codex": (home / ".codex").exists(),
        "cursor": (home / ".cursor").exists(),
        "dsh": (home / ".dsh").exists(),
    }


def collect_snapshot(state_dir: Path | None = None) -> dict:
    home = Path.home()
    state = state_dir or (home / ".better-ai-windows")
    cfg_file = state / "config.json"
    cfg = {}
    if cfg_file.is_file():
        try:
            cfg = json.loads(cfg_file.read_text(encoding="utf-8-sig"))
        except (OSError, json.JSONDecodeError):
            cfg = {}

    dev_mode = _read_reg_value(
        winreg.HKEY_LOCAL_MACHINE if winreg else None,
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock",
        "AllowDevelopmentWithoutDevLicense",
        0,
    )
    long_paths = _read_reg_value(
        winreg.HKEY_LOCAL_MACHINE if winreg else None,
        r"SYSTEM\CurrentControlSet\Control\FileSystem",
        "LongPathsEnabled",
        0,
    )
    acp = str(
        _read_reg_value(
            winreg.HKEY_LOCAL_MACHINE if winreg else None,
            r"SYSTEM\CurrentControlSet\Control\Nls\CodePage",
            "ACP",
            "unknown",
        )
    )
    py_exe = sys.executable or shutil.which("python") or ""

    cli_status = {name: bool(shutil.which(name)) for name in GOLDEN_CLIS}
    root_map = str(cfg.get("root_map") or "")
    ev_ipc = probe_everything_ipc()

    return {
        "timestamp": dt.datetime.now().isoformat(timespec="seconds"),
        "os": {
            "system": platform.system(),
            "release": platform.release(),
            "version": platform.version(),
        },
        "drives": _detect_drives(),
        "os_flags": {
            "dev_mode": bool(dev_mode == 1),
            "long_paths": bool(long_paths == 1),
            "acp": acp,
            "python_utf8": os.environ.get("PYTHONUTF8") == "1",
            "real_python": bool(py_exe and not is_store_python_stub(py_exe)),
        },
        "cli": cli_status,
        "apps": _detect_installed_apps(),
        "everything_ipc": ev_ipc,
        "agents": _detect_agents(home),
        "zones": {
            "configured": bool(root_map and Path(root_map).exists()),
            "root_map": root_map,
        },
    }


def _yn(val: bool) -> str:
    return "ON" if val else "OFF"


def _fmt_everything_status(snap: dict) -> str:
    installed = bool(snap.get("apps", {}).get("everything", False))
    ipc = snap.get("everything_ipc")
    if not isinstance(ipc, dict):
        return _yn(installed)
    if ipc.get("ipc_ready"):
        cnt = ipc.get("indexed_count")
        return f"ON (IPC ready, {cnt:,} items)" if isinstance(cnt, int) else "ON (IPC ready)"
    if installed or ipc.get("installed"):
        return "INSTALLED (IPC not ready)"
    return "OFF"


def render_comparison_markdown(before: dict, after: dict) -> str:
    b_flags = before.get("os_flags", {})
    a_flags = after.get("os_flags", {})
    b_cli = before.get("cli", {})
    a_cli = after.get("cli", {})
    b_apps = before.get("apps", {})
    a_apps = after.get("apps", {})

    b_cli_ok = [k for k, v in b_cli.items() if v]
    a_cli_ok = [k for k, v in a_cli.items() if v]
    newly_added = [k for k in a_cli_ok if not b_cli.get(k)]

    lines = [
        "# Better AI Windows — Upgrade Comparison Report",
        "",
        f"- **Before Snapshot**: `{before.get('timestamp', 'N/A')}`",
        f"- **After Snapshot**: `{after.get('timestamp', 'N/A')}`",
        f"- **OS**: `{after.get('os', {}).get('system', 'Windows')} {after.get('os', {}).get('release', '')}`",
        "",
        "## Before vs. After",
        "",
        "| Dimension | Before | After |",
        "|---|---|---|",
        f"| Developer Mode (开发者模式) | {_yn(b_flags.get('dev_mode', False))} | {_yn(a_flags.get('dev_mode', False))} |",
        f"| Win32 Long Paths (长路径) | {_yn(b_flags.get('long_paths', False))} | {_yn(a_flags.get('long_paths', False))} |",
        f"| Python UTF-8 (`PYTHONUTF8=1`) | {_yn(b_flags.get('python_utf8', False))} | {_yn(a_flags.get('python_utf8', False))} |",
        f"| Golden CLI Ready | {len(b_cli_ok)}/{len(b_cli)} | {len(a_cli_ok)}/{len(a_cli)} (Added: {', '.join(newly_added) or 'None'}) |",
        f"| Everything + `es` Search | {_fmt_everything_status(before)} | {_fmt_everything_status(after)} |",
        f"| QuickLook Space Preview | {_yn(b_apps.get('quicklook', False))} | {_yn(a_apps.get('quicklook', False))} |",
        f"| Microsoft PowerToys | {_yn(b_apps.get('powertoys', False))} | {_yn(a_apps.get('powertoys', False))} |",
        f"| Block-Zone Asset Map (`zone`) | {_yn(before.get('zones', {}).get('configured', False))} | {_yn(after.get('zones', {}).get('configured', False))} |",
        "",
        "## Detected Coding Agents",
        "",
        ", ".join(f"`{k}`" for k, v in after.get("agents", {}).items() if v) or "(none detected)",
        "",
        "---",
        "*Generated by [Better AI Windows](https://github.com/ziqingziqing/better-ai-windows) — Created by Hanqing & Gemini.*",
        "",
    ]
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Better AI Windows environment doctor.")
    parser.add_argument("--json", action="store_true", dest="as_json", help="Print snapshot as JSON.")
    parser.add_argument("--save-before", action="store_true", help="Save before.json snapshot.")
    parser.add_argument("--save-after", action="store_true", help="Save after.json snapshot.")
    parser.add_argument("--report", default="", help="Write comparison Markdown report to path.")
    parser.add_argument("--state-dir", default="", help="Override state directory.")
    args = parser.parse_args(argv)

    state_dir = Path(args.state_dir).resolve() if args.state_dir else (Path.home() / ".better-ai-windows")
    snap = collect_snapshot(state_dir=state_dir)
    snap_dir = state_dir / "snapshots"

    if args.save_before:
        snap_dir.mkdir(parents=True, exist_ok=True)
        (snap_dir / "before.json").write_text(json.dumps(snap, indent=2, ensure_ascii=False), encoding="utf-8")

    if args.save_after:
        snap_dir.mkdir(parents=True, exist_ok=True)
        (snap_dir / "after.json").write_text(json.dumps(snap, indent=2, ensure_ascii=False), encoding="utf-8")

    if args.report:
        before_file = snap_dir / "before.json"
        before = json.loads(before_file.read_text(encoding="utf-8")) if before_file.is_file() else snap
        report_md = render_comparison_markdown(before, snap)
        out_path = Path(args.report)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(report_md, encoding="utf-8")

    if args.as_json:
        print(json.dumps(snap, indent=2, ensure_ascii=False))
    else:
        flags = snap["os_flags"]
        cli_ok = sum(1 for v in snap["cli"].values() if v)
        print("=== Better AI Windows Doctor ===")
        drive_parts = [f"{d['letter']}: ({d['free_gb']}G free)" for d in snap["drives"]]
        print(f"Drives     : {', '.join(drive_parts)}")
        print(f"OS Flags   : DevMode={_yn(flags['dev_mode'])} | LongPaths={_yn(flags['long_paths'])} | PYTHONUTF8={_yn(flags['python_utf8'])}")
        print(f"Golden CLI : {cli_ok}/{len(snap['cli'])} ready")
        print(f"Apps       : " + " | ".join(f"{k}={_yn(v)}" for k, v in snap["apps"].items()))
        ev_ipc = snap.get("everything_ipc") or {}
        if ev_ipc.get("status") == "ipc_not_ready":
            print(f"Everything : IPC NOT READY — {ev_ipc.get('hint')}")
        elif ev_ipc.get("status") == "ready":
            print(f"Everything : IPC ready ({ev_ipc.get('indexed_count'):,} indexed items)")
        print(f"Agents     : " + (", ".join(k for k, v in snap["agents"].items() if v) or "none"))

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
