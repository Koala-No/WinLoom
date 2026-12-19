import importlib.util
import json
import subprocess
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
DOCTOR_PATH = REPO_ROOT / "scripts" / "doctor.py"


def load_doctor():
    assert DOCTOR_PATH.exists(), f"Missing {DOCTOR_PATH}"
    spec = importlib.util.spec_from_file_location("doctor", DOCTOR_PATH)
    mod = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(mod)
    return mod


def test_is_store_python_stub_distinguishes_store_alias_from_real_python():
    doc = load_doctor()
    assert doc.is_store_python_stub(r"C:\Users\YourName\AppData\Local\Microsoft\WindowsApps\python.exe") is True
    assert doc.is_store_python_stub(r"C:\Users\YourName\AppData\Local\Microsoft\WindowsApps\python3.exe") is True
    assert doc.is_store_python_stub(r"C:\Python312\python.exe") is False


def test_collect_snapshot_structure_and_readonly(tmp_path):
    doc = load_doctor()
    # Write a UTF-8 BOM config.json (as PS 5.1 Set-Content -Encoding UTF8 produces)
    fake_map = tmp_path / "ROOT_MAP.md"
    fake_map.write_text("# map\n", encoding="utf-8")
    cfg_bytes = b"\xef\xbb\xbf" + json.dumps({"root_map": str(fake_map)}).encode("utf-8")
    (tmp_path / "config.json").write_bytes(cfg_bytes)

    snap = doc.collect_snapshot(state_dir=tmp_path)
    for key in ("timestamp", "os", "drives", "os_flags", "cli", "apps", "agents", "zones"):
        assert key in snap
    assert isinstance(snap["drives"], list) and len(snap["drives"]) >= 1
    assert "dev_mode" in snap["os_flags"]
    assert "long_paths" in snap["os_flags"]
    assert snap["zones"]["configured"] is True
    assert snap["zones"]["root_map"] == str(fake_map)


def test_render_comparison_markdown_shows_before_and_after_deltas():
    doc = load_doctor()
    before = {
        "timestamp": "2026-01-01T00:00:00",
        "os": {"system": "Windows", "release": "11", "version": "10.0.26100"},
        "drives": [{"letter": "C", "free_gb": 100.0, "total_gb": 250.0}],
        "os_flags": {"dev_mode": False, "long_paths": False, "acp": "936", "python_utf8": False},
        "cli": {"scoop": False, "es": False, "rg": False, "fd": False, "jq": False},
        "apps": {"everything": False, "quicklook": False, "powertoys": False},
        "agents": {"claude": True, "gemini": False},
        "zones": {"configured": False, "root_map": ""},
    }
    after = {
        "timestamp": "2026-01-01T00:10:00",
        "os": {"system": "Windows", "release": "11", "version": "10.0.26100"},
        "drives": [{"letter": "C", "free_gb": 99.5, "total_gb": 250.0}],
        "os_flags": {"dev_mode": True, "long_paths": True, "acp": "936", "python_utf8": True},
        "cli": {"scoop": True, "es": True, "rg": True, "fd": True, "jq": True},
        "apps": {"everything": True, "quicklook": True, "powertoys": True},
        "agents": {"claude": True, "gemini": True},
        "zones": {"configured": True, "root_map": r"C:\Users\YourName\AIWorkspace\10_AI_ZONES\ROOT_MAP.md"},
    }
    md = doc.render_comparison_markdown(before, after)
    assert "Developer Mode" in md or "开发者模式" in md
    assert "Long Paths" in md or "长路径" in md
    assert "scoop" in md.lower()
    assert "Everything" in md


def test_doctor_cli_saves_before_after_and_generates_report(tmp_path):
    assert DOCTOR_PATH.exists(), f"Missing {DOCTOR_PATH}"
    state_dir = tmp_path / "state"
    report_path = tmp_path / "upgrade-report.md"

    r1 = subprocess.run(
        [sys.executable, str(DOCTOR_PATH), "--state-dir", str(state_dir), "--save-before", "--json"],
        capture_output=True,
        text=True,
        check=True,
    )
    data = json.loads(r1.stdout)
    assert "cli" in data
    assert (state_dir / "snapshots" / "before.json").exists()

    subprocess.run(
        [
            sys.executable,
            str(DOCTOR_PATH),
            "--state-dir",
            str(state_dir),
            "--save-after",
            "--report",
            str(report_path),
        ],
        capture_output=True,
        text=True,
        check=True,
    )
    assert (state_dir / "snapshots" / "after.json").exists()
    assert report_path.exists()
    assert "Better AI Windows" in report_path.read_text(encoding="utf-8")


def test_probe_everything_ipc_distinguishes_ready_vs_ipc_not_ready(monkeypatch):
    doc = load_doctor()

    # Case 1: es installed and IPC returns result count
    monkeypatch.setattr(doc.shutil, "which", lambda name: r"C:\scoop\shims\es.exe" if name == "es" else None)

    class OkProc:
        returncode = 0
        stdout = "123456\n"
        stderr = ""

    monkeypatch.setattr(doc.subprocess, "run", lambda *a, **kw: OkProc())
    res_ok = doc.probe_everything_ipc()
    assert res_ok["installed"] is True
    assert res_ok["ipc_ready"] is True
    assert res_ok["indexed_count"] == 123456
    assert res_ok["status"] == "ready"

    # Case 2: es installed, but Everything IPC window is unavailable (Error 8)
    class ErrProc:
        returncode = 8
        stdout = ""
        stderr = "Error 8: Everything IPC window not found.\n"

    monkeypatch.setattr(doc.subprocess, "run", lambda *a, **kw: ErrProc())
    res_err = doc.probe_everything_ipc()
    assert res_err["installed"] is True
    assert res_err["ipc_ready"] is False
    assert res_err["status"] == "ipc_not_ready"

    # Comparison markdown must NOT report false-positive ON when IPC is not ready
    snap_ipc_down = {
        "timestamp": "2026-01-01T00:00:00",
        "os": {"system": "Windows", "release": "11", "version": "10.0"},
        "drives": [{"letter": "C", "free_gb": 50.0, "total_gb": 100.0}],
        "os_flags": {"dev_mode": True, "long_paths": True, "python_utf8": True},
        "cli": {"es": True},
        "apps": {"everything": True, "quicklook": False, "powertoys": False},
        "everything_ipc": res_err,
        "agents": {},
        "zones": {"configured": False, "root_map": ""},
    }
    md = doc.render_comparison_markdown(snap_ipc_down, snap_ipc_down)
    assert "IPC not ready" in md
