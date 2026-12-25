//! Integration checks on the built `wloom` binary and repository integrity
//! (PowerShell BOM/AST, docs & asset consistency, red lines, E2E subcommands).
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn wloom() -> Command {
    Command::new(env!("CARGO_BIN_EXE_wloom"))
}

fn tmp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("wloom-it-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

const PS_FILES: [&str; 12] = [
    "bootstrap.ps1",
    "templates/pwsh-utf8-profile.ps1",
    "scripts/modules/01-cli-scoop.ps1",
    "scripts/modules/02-search-everything.ps1",
    "scripts/modules/03-os-unlock.ps1",
    "scripts/modules/04-mac-feel.ps1",
    "scripts/modules/06-privacy-safe.ps1",
    "scripts/modules/linux-common.ps1",
    "scripts/modules/05-linux-desktop.ps1",
    "scripts/modules/08-linux-cli.ps1",
    "scripts/modules/09-wsl-bridge.ps1",
    "scripts/modules/07-developer-tools.ps1",
];

#[test]
fn version_flag_prints_version() {
    let out = wloom().arg("--version").output().unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.trim().starts_with("wloom 1.4.0"), "got: {s}");
}

#[test]
fn privacy_gate_passes_on_this_repo() {
    let out = wloom().args(["privacy-gate", "--repo"]).arg(repo_root()).output().unwrap();
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "privacy gate failed:\n{s}");
    assert!(s.contains("0 findings"), "unexpected output: {s}");
}

#[test]
fn powershell_scripts_have_utf8_bom_and_no_ps7_only_operator() {
    let root = repo_root();
    for rel in PS_FILES {
        let p = root.join(rel);
        assert!(p.is_file(), "missing PowerShell file: {rel}");
        let raw = fs::read(&p).unwrap();
        assert!(raw.starts_with(&[0xEF, 0xBB, 0xBF]), "{rel} must keep UTF-8 BOM for PS 5.1");
        let text = String::from_utf8_lossy(&raw).to_string();
        assert!(!text.contains("??"), "{rel} must not use PS7-only ?? operator");
    }
}

#[test]
fn powershell_scripts_parse_cleanly_under_windows_powershell() {
    let root = repo_root();
    let mut cmd = String::from("$bad=0; ");
    for rel in PS_FILES {
        let p = root.join(rel).to_string_lossy().replace('\'', "''");
        cmd.push_str(&format!("$e=$null; [System.Management.Automation.Language.Parser]::ParseFile('{p}',[ref]$null,[ref]$e)|Out-Null; if($e.Count -gt 0){{ $e | ForEach-Object {{ Write-Output ('{p}: ' + $_.Message) }}; $bad=1 }}; "));
    }
    cmd.push_str("exit $bad");
    let out = Command::new("powershell.exe").args(["-NoProfile", "-Command", &cmd]).output().unwrap();
    assert!(out.status.success(), "PowerShell parse errors:\n{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
}

#[test]
fn brand_assets_and_docs_stay_consistent_without_legacy_typos() {
    let root = repo_root();
    for rel in [
        "scripts/doctor.py",
        "scripts/privacy-gate.py",
        "scripts/modules/05-zone-tree.py",
        "scripts/modules/07-agent-sync.py",
        "assets/winsprig.png",
        "assets/winsprig.ico",
        "skills/winsprig/SKILL.md",
    ] {
        assert!(!root.join(rel).exists(), "obsolete file should be removed: {rel}");
    }
    for asset in ["assets/winloom.svg", "assets/winloom.png", "assets/winloom.ico"] {
        assert!(root.join(asset).is_file(), "missing WinLoom icon asset: {asset}");
    }
    let plugin: serde_json::Value = serde_json::from_str(&fs::read_to_string(root.join(".claude-plugin/plugin.json")).unwrap()).unwrap();
    assert_eq!(plugin["version"], "1.4.0");
    assert_eq!(plugin["name"], "winloom");
    let cargo = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    assert!(cargo.contains("version = \"1.4.0\""));
    for rel in ["SKILL.md", "README.md", "README.en.md", "skills/winloom/SKILL.md"] {
        let text = fs::read_to_string(root.join(rel)).unwrap();
        assert!(!text.contains("doctor.py"), "{rel} still references doctor.py");
        assert!(!text.contains("privacy-gate.py"), "{rel} still references privacy-gate.py");
        assert!(!text.contains(". aw.exe"), "{rel} contains unescaped backspace typo '. aw.exe'");
    }
}

#[test]
fn skill_mirror_ci_template_and_credits_stay_consistent() {
    let root = repo_root();
    let skill = fs::read_to_string(root.join("SKILL.md")).unwrap();
    let nested = fs::read_to_string(root.join("skills/winloom/SKILL.md")).unwrap();
    assert_eq!(skill, nested, "skills/winloom/SKILL.md must mirror root SKILL.md");
    assert!(skill.contains("name: winloom"));
    assert!(
        skill.contains("wloom doctor --save-before")
            && skill.contains("wloom agent-sync sync")
            && skill.contains("wloom zone")
            && skill.contains("wloom self-install")
    );
    for rel in ["bootstrap.ps1", "scripts/modules/01-cli-scoop.ps1", "scripts/modules/02-search-everything.ps1", "scripts/modules/03-os-unlock.ps1", "scripts/modules/04-mac-feel.ps1", "scripts/modules/06-privacy-safe.ps1"] {
        assert!(root.join(rel).is_file(), "referenced module missing: {rel}");
    }
    let ci = fs::read_to_string(root.join(".github/workflows/ci.yml")).unwrap();
    let ci_tpl = fs::read_to_string(root.join("templates/github-actions-ci.yml")).unwrap();
    assert_eq!(ci, ci_tpl, "templates/github-actions-ci.yml must match the active workflow");
    assert!(ci.contains("cargo test") && ci.contains("wloom.exe privacy-gate"), "CI must run cargo test + wloom privacy gate");
    for doc in ["README.md", "README.en.md"] {
        let t = fs::read_to_string(root.join(doc)).unwrap();
        for credit in ["Koala-No", "Hanqing", "Gemini", "DeepSeek"] {
            assert!(t.contains(credit), "{doc} must credit {credit}");
        }
    }
}

#[test]
fn powershell_modules_keep_red_lines_git_order_and_reversible_switches() {
    let root = repo_root();
    let priv_txt = fs::read_to_string(root.join("scripts/modules/06-privacy-safe.ps1")).unwrap();
    for forbidden in ["Set-NetFirewallProfile", "NetFirewallRule", "Set-NetIP", "ProxyServer", "TermService"] {
        assert!(!priv_txt.contains(forbidden), "forbidden network/firewall/RDP token found in 06-privacy-safe.ps1: {forbidden}");
    }

    // Regression guard: 01-cli-scoop.ps1 must ensure main/git BEFORE calling `scoop bucket add extras`.
    let scoop_txt = fs::read_to_string(root.join("scripts/modules/01-cli-scoop.ps1")).unwrap();
    let git_pos = scoop_txt.find("scoop install main/git").expect("01-cli-scoop must install main/git when missing");
    let bucket_pos = scoop_txt.find("scoop bucket add extras").expect("01-cli-scoop must add extras bucket");
    assert!(git_pos < bucket_pos, "01-cli-scoop.ps1 must ensure git BEFORE adding extras bucket");

    let ev_txt = fs::read_to_string(root.join("scripts/modules/02-search-everything.ps1")).unwrap();
    assert!(ev_txt.contains("[switch]$Restore"), "02-search-everything.ps1 must expose -Restore");
    assert!(ev_txt.contains("Everything_WinLoom") && ev_txt.contains("Everything_BetterAIWin"));
    assert!(ev_txt.contains("Find-ExistingEverything") && ev_txt.contains("Update-EverythingIni"));
    let admin_start = ev_txt.find("if ($isAdmin)").expect("admin block");
    let tail = &ev_txt[admin_start..];
    let upd = tail.find("Update-EverythingIni -IniPath $evIni").expect("INI upsert before service start");
    let start = tail.find("Start-Service -Name 'Everything'").expect("service start");
    assert!(upd < start, "02-search-everything.ps1 must update Everything.ini BEFORE starting the NTFS service");

    let mac_txt = fs::read_to_string(root.join("scripts/modules/04-mac-feel.ps1")).unwrap();
    assert!(mac_txt.contains("[switch]$Restore") && mac_txt.contains("QuickLook_WinLoom") && mac_txt.contains("QuickLook_BetterAIWin"));

    let os_txt = fs::read_to_string(root.join("scripts/modules/03-os-unlock.ps1")).unwrap();
    assert!(
        os_txt.contains("Remove-ManagedProfileBlock")
            && os_txt.contains("[switch]$HardRestore")
            && os_txt.contains("core.longpaths")
            && os_txt.contains("core.quotepath")
            && os_txt.contains("Update-EverythingIni")
            && os_txt.contains("admin-snapshot.json")
    );
}

#[test]
fn doctors_run_is_read_only_and_cli_report_pipeline_works() {
    let out = wloom().args(["doctor", "--json"]).output().unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    for key in ["timestamp", "os", "drives", "os_flags", "cli", "cli_summary", "apps", "everything_ipc", "agents", "rule_managers", "zones", "xdg", "linux_bridge"] {
        assert!(v.get(key).is_some(), "doctor json missing key {key}");
    }
    assert!(v["cli"].get("rg").is_some());

    let t = tmp_dir("doctor");
    let state = t.join("state");
    let report = t.join("report.md");
    let out = wloom()
        .args(["doctor", "--state-dir"])
        .arg(&state)
        .args(["--save-before", "--save-after", "--report"])
        .arg(&report)
        .output()
        .unwrap();
    assert!(out.status.success(), "doctor pipeline failed: {}", String::from_utf8_lossy(&out.stderr));
    assert!(state.join("snapshots").join("before.json").is_file());
    assert!(state.join("snapshots").join("after.json").is_file());
    let md = fs::read_to_string(&report).unwrap();
    assert!(md.contains("Before vs. After") && md.contains("WinLoom (经纬)") && md.contains("Golden CLI Ready"));
    let _ = fs::remove_dir_all(&t);
}

#[test]
fn zone_cli_init_adopt_shim_audit_find_work_end_to_end() {
    let t = tmp_dir("zone");
    let state = t.join("state");
    let hot = t.join("D");
    let cold = t.join("E");
    let shim_dir = t.join("bin");
    let out = wloom()
        .args(["zone", "--state-dir"])
        .arg(&state)
        .arg("init")
        .arg("--hot-root")
        .arg(&hot)
        .arg("--cold-root")
        .arg(&cold)
        .args(["--mode", "scaffold", "--install-shim"])
        .arg(&shim_dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "zone init failed: {}", String::from_utf8_lossy(&out.stderr));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["zone_count"], serde_json::json!(7));
    assert!(PathBuf::from(v["manifest_path"].as_str().unwrap()).is_file());
    assert!(hot.join("20_PROJECTS").is_dir() && cold.join("90_ARCHIVE").is_dir());
    let shim = shim_dir.join("zone.cmd");
    assert!(shim.is_file(), "shim zone.cmd not created");
    let shim_txt = fs::read_to_string(&shim).unwrap();
    assert!(shim_txt.contains("zone --manifest"), "shim must call `wloom zone --manifest`: {shim_txt}");
    let audit = wloom().args(["zone", "--state-dir"]).arg(&state).arg("audit").output().unwrap();
    assert!(audit.status.success(), "audit should pass: {}", String::from_utf8_lossy(&audit.stdout));
    let find = wloom().args(["zone", "--state-dir"]).arg(&state).args(["find", "archive"]).output().unwrap();
    let ftxt = String::from_utf8_lossy(&find.stdout);
    assert!(ftxt.contains("[90_ARCHIVE]"), "find output unexpected: {ftxt}");

    // Test `zone adopt` on an existing custom ROOT_MAP.md + doctor recognition
    let custom_map = t.join("Env").join("ROOT_MAP.md");
    fs::create_dir_all(custom_map.parent().unwrap()).unwrap();
    fs::write(&custom_map, "# Custom Map\n").unwrap();
    let state2 = t.join("state2");
    let adopt_out = wloom()
        .args(["zone", "--state-dir"])
        .arg(&state2)
        .arg("adopt")
        .arg(&custom_map)
        .output()
        .unwrap();
    assert!(adopt_out.status.success());
    let doc2 = wloom().args(["doctor", "--json", "--state-dir"]).arg(&state2).output().unwrap();
    let dv2: serde_json::Value = serde_json::from_slice(&doc2.stdout).unwrap();
    assert_eq!(dv2["zones"]["configured"], serde_json::json!(true));
    let _ = fs::remove_dir_all(&t);
}

#[test]
fn tools_self_install_and_rulesync_cli_flows_work_end_to_end() {
    let t = tmp_dir("flows");
    let state = t.join("state");

    // 1. `wloom tools --all --json` and `--print-rules`
    let tools_out = wloom().args(["tools", "--all", "--json"]).output().unwrap();
    assert!(tools_out.status.success());
    let arr: serde_json::Value = serde_json::from_slice(&tools_out.stdout).unwrap();
    assert_eq!(arr.as_array().unwrap().len(), 17);

    let map = t.join("ROOT_MAP.md");
    fs::write(&map, "# Map\n").unwrap();
    let rules_out = wloom()
        .args(["tools", "--print-rules", "--root-map"])
        .arg(&map)
        .output()
        .unwrap();
    assert!(rules_out.status.success());
    assert!(String::from_utf8_lossy(&rules_out.stdout).contains("ROOT_MAP.md"));

    // 2. `wloom self-install --no-path` + `--uninstall --no-path`
    let bin = state.join("bin");
    let inst = wloom()
        .args(["self-install", "--state-dir"])
        .arg(&state)
        .args(["--no-path", "--json"])
        .output()
        .unwrap();
    assert!(inst.status.success());
    assert!(bin.join("wloom.exe").is_file() && bin.join("zone.cmd").is_file() && bin.join("baw.cmd").is_file());

    let uninst = wloom()
        .args(["self-install", "--state-dir"])
        .arg(&state)
        .args(["--no-path", "--uninstall"])
        .output()
        .unwrap();
    assert!(uninst.status.success());
    assert!(!bin.join("zone.cmd").exists() && !bin.join("baw.cmd").exists());

    // 3. `wloom agent-sync sync --into-rulesync <dir>` + `rollback`
    let rs_dir = t.join("rulesync-rules");
    let sync_rs = wloom()
        .args(["agent-sync", "--state-dir"])
        .arg(&state)
        .arg("sync")
        .arg("--into-rulesync")
        .arg(&rs_dir)
        .output()
        .unwrap();
    assert!(sync_rs.status.success());
    let rs_file = rs_dir.join("winloom.md");
    assert!(rs_file.is_file());
    assert!(fs::read_to_string(&rs_file).unwrap().contains("<!-- BEGIN:winloom -->"));

    let rb_rs = wloom()
        .args(["agent-sync", "--state-dir"])
        .arg(&state)
        .args(["rollback", "--backup-id", "latest"])
        .output()
        .unwrap();
    assert!(rb_rs.status.success());
    assert!(!rs_file.exists(), "created rulesync source file should be removed on rollback");

    let _ = fs::remove_dir_all(&t);
}

#[test]
fn linux_cli_export_and_xdg_are_portable() {
    let home = tmp_dir("linux-cli");
    let run = |args: &[&str]| {
        let out = wloom().env("USERPROFILE", &home).env("PATH", &home)
            .args(args).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap()
    };
    run(&["xdg", "--dry-run", "--no-registry", "--json"]);
    assert!(!home.join(".config").exists());
    run(&["xdg", "--no-registry", "--json"]);
    for path in [".config", ".local/share", ".cache"] {
        assert!(home.join(path).is_dir());
    }
    assert!(!home.join(".winloom/backups").exists());
    for bin in ["mise.exe", "chezmoi.exe", "eza.exe"] { fs::write(home.join(bin), "").unwrap(); }
    let tools = run(&["tools", "--tools", "mise,chezmoi", "--json"]);
    assert_eq!(tools[0]["package_id"], "jdx.mise");
    assert_eq!(tools[1]["package_id"], "twpayne.chezmoi");
    let path = home.join("test.dsc.yaml");
    let args = ["export", "--dsc", path.to_str().unwrap(), "--json"];
    assert!(!run(&args)["dsc"].as_str().unwrap().contains("eza-community"));
    run(&["export", "--include-linux-cli", "--dsc", path.to_str().unwrap(), "--json"]);
    let yaml = fs::read_to_string(path).unwrap();
    for item in ["0.2.0", "Microsoft.WinGet.DSC/WinGetPackage", "jdx.mise", "twpayne.chezmoi", "eza-community.eza"] {
        assert!(yaml.contains(item), "missing {item}");
    }
    assert!(!yaml.contains(home.to_str().unwrap()));
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn linux_modules_in_isolated_profile() {
    let home = tmp_dir("linux modules");
    for provider in ["winget.cmd", "scoop.cmd"] {
        fs::write(home.join(provider), "@echo off\r\necho %* >> \"%USERPROFILE%\\calls.txt\"\r\nexit /b 0\r\n").unwrap();
    }
    let run = |module: &str, args: &[&str], ok: bool| {
        let out = Command::new(std::env::var_os("BAW_TEST_POWERSHELL").unwrap_or_else(|| "powershell.exe".into()))
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(repo_root().join("scripts/modules").join(module)).args(args)
            .env("USERPROFILE", &home).env("HOMEPATH", "sandbox").env("PATH", &home)
            .env("SCOOP", &home).env("LOCALAPPDATA", &home).env("APPDATA", &home)
            .output().unwrap();
        assert_eq!(out.status.success(), ok, "{module} {args:?}: {} {}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    };
    let cli = "08-linux-cli.ps1";
    let desktop = "05-linux-desktop.ps1";
    let wsl = "09-wsl-bridge.ps1";
    let calls = home.join("calls.txt");
    run(desktop, &[], true);
    run(desktop, &["-Restore"], true);
    run(desktop, &["-Apps", "glazewm"], true);
    run(desktop, &["-Install"], false);
    run(cli, &["-ConfigureShell", "-DryRun"], true);
    assert!(!calls.exists() && !home.join("Documents").exists());
    run(cli, &["-Tools", "eza", "-ConfigureShell"], true);
    assert!(fs::read_to_string(&calls).unwrap().contains("main/eza"));
    run(cli, &["-Tools", "just", "-ConfigureShell", "-Provider", "WinGet"], true);
    assert!(fs::read_to_string(&calls).unwrap().contains("casey.just --exact --source winget --no-upgrade"));
    let profile = home.join("Documents/PowerShell/Microsoft.PowerShell_profile.ps1");
    let text = fs::read_to_string(&profile).unwrap();
    assert_eq!(text.matches("# BEGIN:winloom-shell").count(), 1);
    fs::write(&profile, format!("{text}# custom edit")).unwrap();
    run(cli, &["-Rollback"], true);
    let text = fs::read_to_string(profile).unwrap();
    assert!(text.contains("# custom edit") && !text.contains("winloom-shell"));
    let config = home.join(".wslconfig");
    let original = "[WSL2]\nmemory=4GB\nNetworkingMode=nat\n[custom]\nkeep=true\n";
    fs::write(&config, original).unwrap();
    run(wsl, &["-Force", "-DryRun"], true);
    assert_eq!(fs::read_to_string(&config).unwrap(), original);
    run(wsl, &["-Force"], true);
    run(wsl, &["-Force"], true);
    let text = fs::read_to_string(&config).unwrap();
    assert_eq!(text.to_lowercase().matches("networkingmode=").count(), 1);
    assert_eq!(text.to_lowercase().matches("[wsl2]").count(), 1);
    assert!(!text.to_lowercase().contains("=nat"));
    for item in ["memory=4GB", "keep=true", "networkingMode=mirrored", "autoMemoryReclaim=gradual", "sparseVhd=true", "dnsTunneling=true"] {
        assert!(text.contains(item));
    }
    run(wsl, &["-Restore"], true);
    assert_eq!(fs::read_to_string(&config).unwrap(), original);
    fs::remove_file(&config).unwrap();
    run(wsl, &["-Force"], true);
    run(wsl, &["-Restore"], true);
    assert!(!config.exists());
    fs::remove_dir_all(home).unwrap();
}
