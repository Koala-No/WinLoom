import importlib.util
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
SYNC_PATH = REPO_ROOT / "scripts" / "modules" / "07-agent-sync.py"


def load_sync():
    assert SYNC_PATH.exists(), f"Missing {SYNC_PATH}"
    spec = importlib.util.spec_from_file_location("agent_sync", SYNC_PATH)
    mod = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(mod)
    return mod


def test_merge_managed_block_is_idempotent_and_preserves_user_content():
    mod = load_sync()
    original = "# My Personal Rules\n\n中文规则保留原样。\n"
    first = mod.merge_managed_block(original, "Block v1")
    assert "# My Personal Rules" in first
    assert "中文规则保留原样。" in first
    assert mod.BEGIN_MARKER in first and mod.END_MARKER in first
    assert "Block v1" in first

    second = mod.merge_managed_block(first, "Block v2")
    assert second.count(mod.BEGIN_MARKER) == 1
    assert second.count(mod.END_MARKER) == 1
    assert "Block v1" not in second
    assert "Block v2" in second
    assert second.startswith(original)


def test_sync_agents_and_rollback_restores_existing_and_removes_created(tmp_path):
    mod = load_sync()
    home = tmp_path / "home"
    backup_root = tmp_path / "backups"
    (home / ".claude").mkdir(parents=True)
    (home / ".gemini").mkdir(parents=True)

    claude_md = home / ".claude" / "CLAUDE.md"
    original_claude = "# Existing Claude Rules\nDo not delete me.\n"
    claude_md.write_bytes(original_claude.encode("utf-8"))

    gemini_md = home / ".gemini" / "GEMINI.md"
    # Does not exist yet -> should be created on sync and deleted on rollback
    assert not gemini_md.exists()

    targets = mod.detect_agent_targets(home)
    names = {t["name"] for t in targets}
    assert "claude" in names and "gemini" in names

    ctx = {
        "scoop_dir": r"C:\Users\YourName\scoop",
        "root_map": r"C:\Users\YourName\AIWorkspace\10_AI_ZONES\ROOT_MAP.md",
        "clis": ["zone", "es", "rg", "fd", "jq", "fzf", "bat", "7z", "scoop"],
    }

    # Dry run must not mutate anything
    mod.sync_agents(targets, ctx, backup_root, dry_run=True)
    assert claude_md.read_bytes() == original_claude.encode("utf-8")
    assert not gemini_md.exists()

    # Real sync preserves LF line endings in existing LF-only file
    res = mod.sync_agents(targets, ctx, backup_root, dry_run=False)
    assert res["updated_count"] >= 2
    synced_bytes = claude_md.read_bytes()
    assert b"\r\n" not in synced_bytes, "LF-only file should not be converted to CRLF"
    assert original_claude.encode("utf-8") in synced_bytes
    assert mod.BEGIN_MARKER.encode("utf-8") in synced_bytes
    assert gemini_md.exists()

    # Reject path-traversal backup_id
    bad_rb = mod.rollback_sync(backup_root, "../escape")
    assert bad_rb.get("error")

    # Rollback latest restores exact bytes & deletes newly created file
    rb = mod.rollback_sync(backup_root, "latest")
    assert rb["restored_count"] >= 2
    assert claude_md.read_bytes() == original_claude.encode("utf-8")
    assert not gemini_md.exists()


def test_detect_agent_targets_includes_dsh_agents_md(tmp_path):
    mod = load_sync()
    home = tmp_path / "home"
    (home / ".dsh").mkdir(parents=True)
    targets = mod.detect_agent_targets(home)
    dsh = [t for t in targets if t["name"] == "dsh"]
    assert len(dsh) == 1, "DSH (~/.dsh) must be auto-detected as a sync target"
    dsh_path = Path(dsh[0]["path"])
    assert dsh_path.name == "AGENTS.md" and dsh_path.parent.name == ".dsh"


def test_default_rollback_strips_managed_block_without_erasing_post_sync_user_edits(tmp_path):
    mod = load_sync()
    home = tmp_path / "home"
    backup_root = tmp_path / "backups"
    (home / ".claude").mkdir(parents=True)
    (home / ".gemini").mkdir(parents=True)

    claude_md = home / ".claude" / "CLAUDE.md"
    claude_md.write_text("# Original Rules\nKeep me.\n", encoding="utf-8")
    gemini_md = home / ".gemini" / "GEMINI.md"  # created fresh during sync

    targets = mod.detect_agent_targets(home)
    ctx = {"scoop_dir": r"C:\Users\YourName\scoop", "root_map": r"C:\Users\YourName\AI\ROOT_MAP.md", "clis": ["es", "rg"]}
    mod.sync_agents(targets, ctx, backup_root, dry_run=False)

    # User adds new personal rules AFTER sync in both existing and newly created files
    claude_md.write_text(
        claude_md.read_text(encoding="utf-8") + "\n## Added After Sync\nMust survive rollback!\n",
        encoding="utf-8",
    )
    gemini_md.write_text(
        gemini_md.read_text(encoding="utf-8") + "\n# User Later Notes\nDo not delete file.\n",
        encoding="utf-8",
    )

    rb = mod.rollback_sync(backup_root, "latest")
    assert rb["restored_count"] >= 2

    claude_after = claude_md.read_text(encoding="utf-8")
    assert mod.BEGIN_MARKER not in claude_after and mod.END_MARKER not in claude_after
    assert "# Original Rules" in claude_after
    assert "Must survive rollback!" in claude_after

    # Newly created file had user content added later -> must NOT be deleted on default rollback
    assert gemini_md.exists()
    gemini_after = gemini_md.read_text(encoding="utf-8")
    assert mod.BEGIN_MARKER not in gemini_after
    assert "Do not delete file." in gemini_after

    # --hard-restore restores exact pre-sync backup snapshot
    rb_hard = mod.rollback_sync(backup_root, "latest", hard_restore=True)
    assert rb_hard["restored_count"] >= 2
    assert claude_md.read_text(encoding="utf-8") == "# Original Rules\nKeep me.\n"
    assert not gemini_md.exists()


def test_detect_agent_targets_supports_exclude_filter(tmp_path):
    mod = load_sync()
    home = tmp_path / "home"
    for d in (".claude", ".gemini", ".codex", ".dsh"):
        (home / d).mkdir(parents=True)

    targets = mod.detect_agent_targets(home, exclude=["gemini", "DSH"])
    names = {t["name"] for t in targets}
    assert "claude" in names and "codex" in names
    assert "gemini" not in names and "dsh" not in names
