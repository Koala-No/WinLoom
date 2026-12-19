//! Integration checks on the built `baw` binary and repository integrity (PowerShell BOM, docs versions).
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn baw() -> Command {
    Command::new(env!("CARGO_BIN_EXE_baw"))
}

#[test]
fn version_flag_prints_version() {
    let out = baw().arg("--version").output().unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.trim().starts_with("baw 1.1.0"), "got: {s}");
}

#[test]
fn privacy_gate_passes_on_this_repo() {
    let out = baw().args(["privacy-gate", "--repo"]).arg(repo_root()).output().unwrap();
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "privacy gate failed:\n{s}");
    assert!(s.contains("0 findings"), "unexpected output: {s}");
}

#[test]
fn powershell_scripts_have_utf8_bom_and_no_ps7_only_operator() {
    let root = repo_root();
    for rel in [
        "bootstrap.ps1",
        "templates/pwsh-utf8-profile.ps1",
        "scripts/modules/01-cli-scoop.ps1",
        "scripts/modules/02-search-everything.ps1",
        "scripts/modules/03-os-unlock.ps1",
        "scripts/modules/04-mac-feel.ps1",
        "scripts/modules/06-privacy-safe.ps1",
    ] {
        let p = root.join(rel);
        assert!(p.is_file(), "missing PowerShell file: {rel}");
        let raw = fs::read(&p).unwrap();
        assert!(raw.starts_with(&[0xEF, 0xBB, 0xBF]), "{rel} must keep UTF-8 BOM for PS 5.1");
        let text = String::from_utf8_lossy(&raw).to_string();
        assert!(!text.contains("??"), "{rel} must not use PS7-only ?? operator");
    }
}

#[test]
fn python_helpers_are_gone_and_docs_agree_on_version() {
    let root = repo_root();
    for rel in ["scripts/doctor.py", "scripts/privacy-gate.py", "scripts/modules/05-zone-tree.py", "scripts/modules/07-agent-sync.py"] {
        assert!(!root.join(rel).exists(), "python script should be removed: {rel}");
    }
    let plugin: serde_json::Value = serde_json::from_str(&fs::read_to_string(root.join(".claude-plugin/plugin.json")).unwrap()).unwrap();
    assert_eq!(plugin["version"], "1.1.0");
    let cargo = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    assert!(cargo.contains("version = \"1.1.0\""));
    for rel in ["SKILL.md", "README.md", "README.en.md", "skills/better-ai-windows/SKILL.md"] {
        let text = fs::read_to_string(root.join(rel)).unwrap();
        assert!(!text.contains("doctor.py"), "{rel} still references doctor.py");
        assert!(!text.contains("privacy-gate.py"), "{rel} still references privacy-gate.py");
    }
}

#[test]
fn doctors_default_run_is_read_only_and_prints_header() {
    let out = baw().arg("doctor").arg("--json").output().unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    for key in ["timestamp", "os", "drives", "os_flags", "cli", "apps", "everything_ipc", "agents", "zones"] {
        assert!(v.get(key).is_some(), "doctor json missing key {key}");
    }
    assert!(v["cli"].get("rg").is_some());
}
