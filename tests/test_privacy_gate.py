import importlib.util
import subprocess
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
GATE_PATH = REPO_ROOT / "scripts" / "privacy-gate.py"


def load_gate():
    assert GATE_PATH.exists(), f"Missing {GATE_PATH}"
    spec = importlib.util.spec_from_file_location("privacy_gate", GATE_PATH)
    mod = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(mod)
    return mod


def test_scan_text_blocks_secrets_real_user_paths_lan_ips_emails_and_local_denylist():
    gate = load_gate()
    dirty = "\n".join(
        [
            "OPENAI_KEY=" + "sk-" + "proj-1234567890abcdef1234567890",
            "GH=" + "ghp_" + "1234567890abcdefghij1234567890",
            "path = C:\\" + "Users\\AliceReal\\Desktop\\notes.txt",
            "fwd = C:/" + "Users/BobReal/Documents/file.md",
            "router = 192." + "168.1.50",
            "internal = 10." + "0.0.5",
            "contact = someone.private" + "@gmail.com",
            "secret_nickname = forbidden_local_token_xyz",
        ]
    )
    findings = gate.scan_text(dirty, "sample.txt", local_denylist=["forbidden_local_token_xyz"])
    rules = {f["rule"] for f in findings}
    assert "secret-token" in rules
    assert "real-user-path" in rules
    assert "private-lan-ip" in rules
    assert "personal-email" in rules
    assert "local-denylist" in rules


def test_scan_text_allows_safe_placeholders_and_rfc5737_examples():
    gate = load_gate()
    clean = "\n".join(
        [
            r"path = C:\Users\<USER>\Documents",
            r"alt = C:\Users\YourName\.gemini\GEMINI.md",
            "loopback = 127.0.0.1",
            "doc_ip = 192.0.2.10",
            "noreply = ziqingziqing@users.noreply.github.com",
            "example = dev@example.com",
        ]
    )
    findings = gate.scan_text(clean, "README.md", local_denylist=["forbidden_local_token_xyz"])
    assert findings == []


def test_scan_git_commits_flags_localhost_and_numeric_emails_and_accepts_noreply(tmp_path):
    gate = load_gate()

    bad_repo = tmp_path / "bad_repo"
    bad_repo.mkdir()
    subprocess.run(["git", "init", "-b", "main"], cwd=bad_repo, check=True, capture_output=True)
    subprocess.run(["git", "config", "user.name", "Dev"], cwd=bad_repo, check=True)
    subprocess.run(["git", "config", "user.email", "99999" + "@localhost"], cwd=bad_repo, check=True)
    (bad_repo / "a.txt").write_text("ok\n", encoding="utf-8")
    subprocess.run(["git", "add", "a.txt"], cwd=bad_repo, check=True)
    subprocess.run(["git", "commit", "-m", "init"], cwd=bad_repo, check=True, capture_output=True)

    bad_findings = gate.scan_git_commits(bad_repo)
    assert any(f["rule"] == "unsafe-git-email" for f in bad_findings)

    good_repo = tmp_path / "good_repo"
    good_repo.mkdir()
    subprocess.run(["git", "init", "-b", "main"], cwd=good_repo, check=True, capture_output=True)
    subprocess.run(["git", "config", "user.name", "Hanqing"], cwd=good_repo, check=True)
    subprocess.run(
        ["git", "config", "user.email", "ziqingziqing@users.noreply.github.com"],
        cwd=good_repo,
        check=True,
    )
    (good_repo / "a.txt").write_text("ok\n", encoding="utf-8")
    subprocess.run(["git", "add", "a.txt"], cwd=good_repo, check=True)
    subprocess.run(["git", "commit", "-m", "init"], cwd=good_repo, check=True, capture_output=True)

    assert gate.scan_git_commits(good_repo) == []


def test_privacy_gate_cli_exits_nonzero_on_violation(tmp_path):
    assert GATE_PATH.exists(), f"Missing {GATE_PATH}"
    dirty_repo = tmp_path / "dirty_cli"
    dirty_repo.mkdir()
    subprocess.run(["git", "init", "-b", "main"], cwd=dirty_repo, check=True, capture_output=True)
    (dirty_repo / "leak.txt").write_text("router=192." + "168.0.1\n", encoding="utf-8")
    subprocess.run(["git", "add", "leak.txt"], cwd=dirty_repo, check=True)

    res = subprocess.run(
        [sys.executable, str(GATE_PATH), "--repo", str(dirty_repo), "--skip-git"],
        capture_output=True,
        text=True,
    )
    assert res.returncode == 1
    assert "private-lan-ip" in res.stdout
