import json
import re
import subprocess
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]

PS_FILES = [
    "bootstrap.ps1",
    "templates/pwsh-utf8-profile.ps1",
    "scripts/modules/01-cli-scoop.ps1",
    "scripts/modules/02-search-everything.ps1",
    "scripts/modules/03-os-unlock.ps1",
    "scripts/modules/04-mac-feel.ps1",
    "scripts/modules/06-privacy-safe.ps1",
]


def test_all_powershell_scripts_exist_have_utf8_bom_and_parse_cleanly():
    for rel in PS_FILES:
        p = REPO_ROOT / rel
        assert p.is_file(), f"Missing PowerShell file: {rel}"
        raw = p.read_bytes()
        assert raw.startswith(b"\xef\xbb\xbf"), f"{rel} must use UTF-8 with BOM for PS 5.1 compatibility"
        text = raw.decode("utf-8-sig")
        assert "??" not in text, f"{rel} must not use PS7-only null-coalescing operator ??"

        ps_cmd = (
            f"$e = $null; "
            f"[System.Management.Automation.Language.Parser]::ParseFile('{str(p)}', [ref]$null, [ref]$e) | Out-Null; "
            f"if ($e.Count -gt 0) {{ $e | ForEach-Object {{ Write-Error $_.Message }}; exit 1 }}"
        )
        for shell_exe in ("pwsh", "powershell.exe"):
            res = subprocess.run([shell_exe, "-NoProfile", "-Command", ps_cmd], capture_output=True, text=True)
            assert res.returncode == 0, f"Syntax errors in {rel} under {shell_exe}: {res.stderr}"

    # Verify modules 02/03/04 read scoop_dir fallback from config.json (not only $env:SCOOP)
    for rel in (
        "scripts/modules/02-search-everything.ps1",
        "scripts/modules/03-os-unlock.ps1",
        "scripts/modules/04-mac-feel.ps1",
    ):
        txt = (REPO_ROOT / rel).read_text(encoding="utf-8-sig")
        assert "config.json" in txt, f"{rel} must read scoop_dir fallback from config.json"
        assert "GetEnvironmentVariable('SCOOP'" in txt, f"{rel} must read User SCOOP env var fallback"

    # Verify 02-search-everything does not use PS 5.1 BOM Set-Content on Everything.ini and switches INI in 03-os-unlock
    ev_txt = (REPO_ROOT / "scripts/modules/02-search-everything.ps1").read_text(encoding="utf-8-sig")
    assert "WriteAllText" in ev_txt, "02-search-everything.ps1 must write BOM-less Everything.ini"
    assert "-replace '\\\\', '\\\\'" not in ev_txt, "02-search-everything.ps1 must not corrupt backslashes"
    os_txt = (REPO_ROOT / "scripts/modules/03-os-unlock.ps1").read_text(encoding="utf-8-sig")
    assert "'auto_include_fixed_volumes'" in os_txt and "Update-EverythingIni" in os_txt, (
        "run-admin-unlock.ps1 must upsert Everything.ini to NTFS mode"
    )
    assert "admin-snapshot.json" in os_txt, "run-admin-unlock.ps1 must snapshot prior HKLM/service state before editing"

    # Verify 06-privacy-safe snapshots & restores SoftLandingDeferralTask
    priv_txt = (REPO_ROOT / "scripts/modules/06-privacy-safe.ps1").read_text(encoding="utf-8-sig")
    assert "Enable-ScheduledTask" in priv_txt, "06-privacy-safe.ps1 must restore SoftLandingDeferralTask on -Restore"


def test_privacy_module_respects_hard_red_lines():
    p = REPO_ROOT / "scripts" / "modules" / "06-privacy-safe.ps1"
    assert p.is_file()
    text = p.read_text(encoding="utf-8-sig")
    for forbidden in ("Set-NetFirewallProfile", "NetFirewallRule", "Set-NetIP", "ProxyServer", "TermService"):
        assert forbidden not in text, f"Forbidden network/firewall/RDP token found: {forbidden}"


def test_skill_files_plugin_manifest_and_readmes_are_consistent_and_credited():
    root_skill = REPO_ROOT / "SKILL.md"
    nested_skill = REPO_ROOT / "skills" / "better-ai-windows" / "SKILL.md"
    assert root_skill.is_file() and nested_skill.is_file()
    skill_text = root_skill.read_text(encoding="utf-8")
    assert skill_text == nested_skill.read_text(encoding="utf-8"), "Mirrored SKILL.md must match root SKILL.md"
    assert re.search(r"^---\r?\n[\s\S]*?name:\s*better-ai-windows[\s\S]*?\r?\n---", skill_text)

    for script_ref in (
        "scripts/doctor.py",
        "scripts/modules/01-cli-scoop.ps1",
        "scripts/modules/02-search-everything.ps1",
        "scripts/modules/03-os-unlock.ps1",
        "scripts/modules/04-mac-feel.ps1",
        "scripts/modules/05-zone-tree.py",
        "scripts/modules/06-privacy-safe.ps1",
        "scripts/modules/07-agent-sync.py",
    ):
        assert script_ref in skill_text, f"SKILL.md missing reference to {script_ref}"
        assert (REPO_ROOT / script_ref).is_file(), f"Referenced script missing: {script_ref}"

    plugin_json = REPO_ROOT / ".claude-plugin" / "plugin.json"
    assert plugin_json.is_file()
    pj = json.loads(plugin_json.read_text(encoding="utf-8"))
    assert pj.get("name") == "better-ai-windows"

    for doc_name in ("README.md", "README.en.md", "LICENSE"):
        doc = (REPO_ROOT / doc_name).read_text(encoding="utf-8")
        assert "Hanqing" in doc and "Gemini" in doc, f"{doc_name} must credit Hanqing and Gemini"

    ci_file = REPO_ROOT / "templates" / "github-actions-ci.yml"
    assert ci_file.is_file()
    ci_text = ci_file.read_text(encoding="utf-8")
    assert "pytest" in ci_text and "privacy-gate.py" in ci_text

    # CI must actually be enabled on GitHub (not just shipped as a template)
    active_ci = REPO_ROOT / ".github" / "workflows" / "ci.yml"
    assert active_ci.is_file(), "Active CI workflow missing: .github/workflows/ci.yml"
    assert active_ci.read_text(encoding="utf-8") == ci_text, ".github/workflows/ci.yml must match templates/github-actions-ci.yml"

    # Both READMEs must credit DeepSeek
    for doc_name in ("README.md", "README.en.md"):
        doc = (REPO_ROOT / doc_name).read_text(encoding="utf-8")
        assert "DeepSeek" in doc, f"{doc_name} must credit DeepSeek"


def test_autostart_entries_have_restore_switches_and_everything_ini_is_written_before_service_start():
    ev_txt = (REPO_ROOT / "scripts/modules/02-search-everything.ps1").read_text(encoding="utf-8-sig")
    assert "[switch]$Restore" in ev_txt, "02-search-everything.ps1 must expose -Restore to remove its autostart entry"
    assert "Remove-ItemProperty -Path $runKey -Name 'Everything_BetterAIWin'" in ev_txt
    admin_start = ev_txt.index("if ($isAdmin)")
    admin_block = ev_txt[admin_start:ev_txt.index("} else {", admin_start)]
    assert admin_block.index("Update-EverythingIni -IniPath $evIni") < admin_block.index("Start-Service -Name 'Everything'"), (
        "02-search-everything.ps1 must update Everything.ini BEFORE starting the NTFS service"
    )

    mac_txt = (REPO_ROOT / "scripts/modules/04-mac-feel.ps1").read_text(encoding="utf-8-sig")
    assert "[switch]$Restore" in mac_txt, "04-mac-feel.ps1 must expose -Restore to remove its autostart entry"
    assert "Remove-ItemProperty -Path $runKey -Name 'QuickLook_BetterAIWin'" in mac_txt


def test_everything_module_reuses_existing_install_and_upserts_ini_in_both_02_and_03(tmp_path):
    ev_txt = (REPO_ROOT / "scripts/modules/02-search-everything.ps1").read_text(encoding="utf-8-sig")
    assert "Find-ExistingEverything" in ev_txt, "02-search-everything.ps1 must detect existing Everything installs (incl. 1.5)"
    assert "Update-EverythingIni" in ev_txt, "02-search-everything.ps1 must upsert Everything.ini keys instead of overwriting"

    os_txt = (REPO_ROOT / "scripts/modules/03-os-unlock.ps1").read_text(encoding="utf-8-sig")
    assert "Update-EverythingIni" in os_txt, "03-os-unlock.ps1 must upsert Everything.ini instead of overwriting"
    # In 03-os-unlock.ps1 generated admin script, INI update must occur BEFORE Start-Service
    ev_block_start = os_txt.index("$evExe = '$evExePath'")
    ev_block = os_txt[ev_block_start:]
    assert ev_block.index("Update-EverythingIni") < ev_block.index("Start-Service -Name 'Everything'"), (
        "03-os-unlock.ps1 must update Everything.ini BEFORE starting the Everything service"
    )
    # Snapshot logic must incrementally merge new keys/services/tasks rather than skipping when snapFile exists
    merge_start = os_txt.index("# Incrementally merge baseline snapshot")
    merge_block = os_txt[merge_start : os_txt.index("foreach (`$r in `$regTargets)", merge_start)]
    assert "$existingSnap" in merge_block and "$seenReg" in merge_block and "$seenSvc" in merge_block and "$seenTask" in merge_block

    # Runtime PowerShell 5.1 verification of Update-EverythingIni preserving user custom keys without UTF-8 BOM
    ini_file = tmp_path / "Everything.ini"
    ini_file.write_text(
        "[Everything]\r\ndark_mode=1\r\nexclude_folders=\"C:\\Temp\"\r\nauto_include_fixed_volumes=0\r\n",
        encoding="utf-8",
    )
    fn_start = ev_txt.index("function Update-EverythingIni")
    fn_end = ev_txt.index("$ScoopDir = Resolve-ScoopDir", fn_start)
    fn_code = ev_txt[fn_start:fn_end]
    runner = tmp_path / "run_upsert.ps1"
    runner.write_text(
        fn_code
        + f"\nUpdate-EverythingIni -IniPath '{str(ini_file)}' -Updates ([ordered]@{{ 'auto_include_fixed_volumes'='1'; 'run_as_admin'='0' }})\n",
        encoding="utf-8-sig",
    )
    res = subprocess.run(
        ["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(runner)],
        capture_output=True,
        text=True,
    )
    assert res.returncode == 0, f"Update-EverythingIni failed under PS 5.1: {res.stderr}"
    raw_out = ini_file.read_bytes()
    assert not raw_out.startswith(b"\xef\xbb\xbf"), "Everything.ini must be written without UTF-8 BOM"
    text_out = raw_out.decode("utf-8")
    assert "dark_mode=1" in text_out, "Existing user setting dark_mode=1 must be preserved"
    assert 'exclude_folders="C:\\Temp"' in text_out, "Existing user exclude_folders must be preserved"
    assert "auto_include_fixed_volumes=1" in text_out
    assert "auto_include_fixed_volumes=0" not in text_out
    assert "run_as_admin=0" in text_out
