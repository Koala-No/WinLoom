import importlib.util
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
ZONE_PATH = REPO_ROOT / "scripts" / "modules" / "05-zone-tree.py"


def load_zone():
    assert ZONE_PATH.exists(), f"Missing {ZONE_PATH}"
    spec = importlib.util.spec_from_file_location("zone_tree", ZONE_PATH)
    mod = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(mod)
    return mod


def test_resolve_default_roots_uses_user_home_on_single_c_drive(tmp_path):
    zt = load_zone()
    hot, cold = zt.resolve_default_roots(["C"], tmp_path)
    assert hot == tmp_path / "AIWorkspace"
    assert cold == tmp_path / "AIWorkspace"
    assert str(hot).upper() != "C:\\"

    hot2, cold2 = zt.resolve_default_roots(["C", "D", "E"], tmp_path)
    assert str(hot2).upper().startswith("D:")
    assert str(cold2).upper().startswith("E:")


def test_register_only_mode_never_moves_existing_files_and_supports_multi_roots_and_state_config(tmp_path):
    zt = load_zone()
    hot = tmp_path / "hot"
    cold = tmp_path / "cold"
    state_dir = tmp_path / "state"
    hot.mkdir()
    cold.mkdir()
    existing = hot / "MyOldProjects"
    existing.mkdir()
    sample = existing / "readme.txt"
    sample.write_text("keep-me", encoding="utf-8")
    (cold / "ColdBackups").mkdir()

    res = zt.init_zones(hot, cold, mode="register-only", dry_run=False, state_dir=state_dir)
    manifest = Path(res["manifest_path"])
    assert manifest.exists()
    assert (manifest.parent / "ROOT_MAP.md").exists()
    assert sample.exists() and sample.read_text(encoding="utf-8") == "keep-me"

    # Audit must pass on multi-root register-only (cold root dirs also registered)
    audit = zt.audit_manifest(manifest)
    assert audit["ok"] is True, f"Unexpected audit issues: {audit['issues']}"

    # State config.json must record root_map without UTF-8 BOM
    cfg_raw = (state_dir / "config.json").read_bytes()
    assert not cfg_raw.startswith(b"\xef\xbb\xbf")
    import json
    cfg = json.loads(cfg_raw.decode("utf-8"))
    assert cfg["root_map"] == str(manifest.parent / "ROOT_MAP.md")

    # Non-ASCII shim path must write cleanly with sys.executable
    shim_dir = tmp_path / "中文路径"
    shim = zt.install_zone_shim(shim_dir, Path(__file__), manifest)
    assert shim.is_file()
    shim_text = shim.read_text(encoding="utf-8")
    assert "chcp 65001" in shim_text
    assert "python.exe" in shim_text.lower() or "python" in shim_text.lower()

    # Re-running init backs up existing asset-tree.json instead of silently clobbering
    zt.init_zones(hot, cold, mode="register-only", dry_run=False, state_dir=state_dir)
    baks = list(manifest.parent.glob("asset-tree.json.*.bak"))
    assert len(baks) >= 1


def test_scaffold_mode_respects_dry_run_and_creates_7_standard_zones(tmp_path):
    zt = load_zone()
    hot = tmp_path / "hot"
    cold = tmp_path / "cold"
    hot.mkdir()
    cold.mkdir()

    zt.init_zones(hot, cold, mode="scaffold", dry_run=True)
    assert not (hot / "10_AI_ZONES").exists()
    assert not (cold / "90_ARCHIVE").exists()

    res = zt.init_zones(hot, cold, mode="scaffold", dry_run=False)
    for zname in ("00_INBOX", "10_AI_ZONES", "20_PROJECTS", "30_MEDIA", "50_APPS", "60_GAMES"):
        assert (hot / zname).is_dir()
        assert (hot / zname / "_ZONE.md").is_file()
    assert (cold / "90_ARCHIVE").is_dir()
    assert (cold / "90_ARCHIVE" / "Bak").is_dir()
    assert (cold / "90_ARCHIVE" / "quarantine").is_dir()
    assert (cold / "90_ARCHIVE" / "_ZONE.md").is_file()

    manifest = Path(res["manifest_path"])
    hits = zt.find_entries(manifest, "quarantine")
    assert len(hits) >= 1
    assert any("90_ARCHIVE" in h["canonical_path"] for h in hits)


def test_audit_manifest_passes_clean_and_flags_unregistered_and_missing_dirs(tmp_path):
    zt = load_zone()
    hot = tmp_path / "hot"
    cold = tmp_path / "cold"
    hot.mkdir()
    cold.mkdir()

    res = zt.init_zones(hot, cold, mode="scaffold", dry_run=False)
    manifest = Path(res["manifest_path"])
    clean = zt.audit_manifest(manifest)
    assert clean["ok"] is True
    assert clean["issues"] == []

    # Create an unregistered stray top-level directory
    (hot / "UnregisteredStray").mkdir()
    dirty = zt.audit_manifest(manifest)
    assert dirty["ok"] is False
    assert any("UnregisteredStray" in i for i in dirty["issues"])

    # Remove a registered directory to trigger missing canonical path error
    (hot / "30_MEDIA" / "_ZONE.md").unlink()
    (hot / "30_MEDIA").rmdir()
    missing = zt.audit_manifest(manifest)
    assert any("30_MEDIA" in i for i in missing["issues"])
