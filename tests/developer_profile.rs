//! Exercise the public bootstrap in a fresh user profile with a synthetic PATH.
//! No real installer, registry edits or network access are needed.
use std::fs;
use std::path::PathBuf;
use std::process::Command;

struct Fixture(PathBuf);

impl Fixture {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("wloom-dev {}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir(&dir).unwrap();
        let fixture = Self(dir);
        fixture.winget(0);
        fixture
    }

    fn winget(&self, code: u32) {
        let script = format!("@echo off\r\necho %* >> \"%USERPROFILE%\\calls.txt\"\r\nexit /b {code}\r\n");
        fs::write(self.0.join("winget.cmd"), script).unwrap();
    }

    fn run(&self, args: &'static str, ok: bool) -> String {
        self.run_on(args, ok, "AMD64")
    }

    fn run_on(&self, args: &'static str, ok: bool, arch: &str) -> String {
        let shell = std::env::var_os("BAW_TEST_POWERSHELL").unwrap_or_else(|| "powershell.exe".into());
        // Windows PowerShell's redirected output otherwise depends on the host code page.
        let script = format!(
            r#"
            [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
            Import-Module Microsoft.PowerShell.Utility -ErrorAction Stop
            function Invoke-WebRequest {{
                param([string]$Uri, [string]$OutFile, [switch]$UseBasicParsing, [int]$TimeoutSec)
                [IO.File]::WriteAllText($OutFile, 'corrupt download')
            }}
            & .\bootstrap.ps1 {args}
        "#
        );
        let result = Command::new(shell)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &script,
            ])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .env("USERPROFILE", &self.0)
            .env("PROCESSOR_ARCHITECTURE", arch)
            .env("TEMP", &self.0)
            .env("TMP", &self.0)
            .env("LOCALAPPDATA", &self.0)
            .env("APPDATA", &self.0)
            .env("SystemDrive", &self.0)
            .env(
                "PATH",
                std::env::join_paths([self.0.clone(), self.0.join("custom/ucrt64/bin")]).unwrap(),
            )
            .env_remove("MSYS2_ROOT")
            .env_remove("JAVA_HOME")
            .env_remove("FNM_DIR")
            .envs(["NVM_HOME", "NVM_SYMLINK"].map(|var| {
                let path = self.0.join(var);
                (var, if path.exists() { path } else { PathBuf::new() })
            }))
            .output()
            .unwrap();
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.status.success(), ok, "{args:?}: {log}");
        log
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn developer_preview_needs_no_build_or_installer() {
    let f = Fixture::new("preview");
    for args in [
        "-Mode Developer",
        "-Mode Developer -Install -Tools uv,nvm,jvms,msys2,task -DryRun",
    ] {
        let log = f.run(args, true);
        for name in ["uv", "nvm", "jvms", "msys2", "task"] {
            assert!(log.contains(name), "{log}");
        }
        assert!(!log.contains("WinLoom (经纬) Doctor"));
        assert!(!f.0.join("calls.txt").exists());
        assert!(!f.0.join(".winloom").exists());
        assert!(!f.0.join(".better-ai-windows").exists());
    }
}

#[test]
fn invalid_requests_fail_before_any_install() {
    let f = Fixture::new("invalid");
    for args in [
        "-Mode Developer -Install",
        "-Mode Developer -Tools uv,typo -Install",
        "-Mode Developer -Tools 'uv,' -Install",
        "-Mode Developer -Tools uv -Install -PrintRules",
        "-Mode Developer -Modules cli -DryRun",
        "-Mode Standard -Tools uv -Install",
    ] {
        f.run(args, false);
        assert!(!f.0.join("calls.txt").exists());
    }
}

#[test]
fn reuses_tools_from_path_and_keeps_standalone_runtimes() {
    let f = Fixture::new("existing");
    for tool in ["uv.exe", "node.exe", "javac.exe", "task.cmd", "msys2_shell.cmd"] {
        fs::write(f.0.join(tool), "").unwrap();
    }
    let log = f.run("-Mode Developer", true);
    for expected in [
        "[reuse] uv",
        "[review] nvm",
        "[review] jvms",
        "[reuse] msys2",
        "[reuse] task",
    ] {
        assert!(log.contains(expected), "{log}");
    }
    f.run("-Mode Developer -Install -Tools rg,uv,task,msys2,nvm", false);
    assert!(!f.0.join("calls.txt").exists());
}

#[test]
fn installs_only_missing_selections_once_without_upgrading() {
    let f = Fixture::new("selected");
    fs::write(f.0.join("uv.exe"), "").unwrap();
    f.run("-Mode Developer -Tools 'uv,task,Task,rg' -Install", true);
    let calls = fs::read_to_string(f.0.join("calls.txt")).unwrap();
    assert_eq!(
        calls.lines().map(str::trim_end).collect::<Vec<_>>(),
        [
            "install --id Task.Task --exact --source winget --no-upgrade",
            "install --id BurntSushi.ripgrep.MSVC --exact --source winget --no-upgrade",
        ]
    );
}

#[test]
fn failed_package_stops_the_batch() {
    let f = Fixture::new("failed");
    f.winget(17);
    let log = f.run("-Mode Developer -Tools uv,task -Install", false);
    assert!(log.contains("17"), "{log}");
    let calls = fs::read_to_string(f.0.join("calls.txt")).unwrap();
    assert!(calls.contains("astral-sh.uv") && !calls.contains("Task.Task"));
}

#[test]
fn developer_rules_are_read_only_and_only_describe_available_tools() {
    let f = Fixture::new("rules");
    for tool in ["uv.exe", "rulesync.cmd", "rg.exe", "fd.exe", "es.exe"] {
        fs::write(f.0.join(tool), "").unwrap();
    }
    let map = f.0.join("资源 [map].md");
    fs::write(&map, "Private contents").unwrap();
    let rule = f.0.join(".codex/AGENTS.md");
    fs::create_dir(f.0.join(".codex")).unwrap();
    fs::write(&rule, "Existing rules").unwrap();
    let args = r#"-Mode Developer -PrintRules -RootMap "$env:USERPROFILE\资源 [map].md""#;
    let log = f.run(args, true);
    for expected in ["uv", "Rulesync", "rg", "fd", "es -n", "资源 [map].md", "lockfiles"] {
        assert!(log.contains(expected), "{log}");
    }
    for absent in ["Private contents", "nvm", "scoop", "[missing]", "[reuse]"] {
        assert!(!log.contains(absent), "{log}");
    }
    assert_eq!(fs::read_to_string(rule).unwrap(), "Existing rules");
    assert!(!f.0.join("calls.txt").exists());
    fs::remove_file(&map).unwrap();
    f.run(args, false);
}

#[test]
fn finds_an_existing_msys2_from_the_active_ucrt64_path() {
    let f = Fixture::new("ucrt");
    fs::create_dir_all(f.0.join("custom/ucrt64/bin")).unwrap();
    fs::write(f.0.join("custom/msys2_shell.cmd"), "").unwrap();
    let log = f.run("-Mode Developer -Tools msys2 -Install", true);
    assert!(log.contains("[reuse] msys2") && log.contains("custom"), "{log}");
    assert!(!f.0.join("calls.txt").exists());
}

#[test]
fn nvm_detects_a_home_or_link_outside_path() {
    let f = Fixture::new("nvm");
    fs::create_dir(f.0.join("NVM_SYMLINK")).unwrap();
    fs::write(f.0.join("NVM_SYMLINK/node.exe"), "").unwrap();
    let args = "-Mode Developer -Tools nvm -Install";
    assert!(f.run(args, false).contains("[review] nvm"));
    fs::create_dir(f.0.join("NVM_HOME")).unwrap();
    fs::write(f.0.join("NVM_HOME/nvm.exe"), "").unwrap();
    assert!(f.run(args, true).contains("[reuse] nvm"));
    assert!(!f.0.join("calls.txt").exists());
}

#[test]
fn new_machine_keeps_nvm_and_msys2_installers_interactive() {
    let f = Fixture::new("new");
    f.run("-Mode Developer -Tools nvm,msys2 -Install", true);
    let calls = fs::read_to_string(f.0.join("calls.txt")).unwrap();
    for id in ["AuthorSoftware.NVMWindows", "MSYS2.MSYS2"] {
        let line = calls.lines().find(|line| line.contains(id)).expect("missing package");
        assert!(
            line.contains("--interactive") && line.contains("--scope user"),
            "{line}"
        );
    }
}

#[test]
fn default_user_installs_survive_a_stale_path() {
    let f = Fixture::new("old-path");
    for app in [".local/bin/uv.exe", "Author Software/nvm/nvm.exe"] {
        let file = f.0.join(app);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "").unwrap();
    }
    let log = f.run("-Mode Developer -Tools nvm,uv -Install", true);
    assert!(log.contains("[reuse] nvm") && log.contains("[reuse] uv"), "{log}");
    assert!(!f.0.join("calls.txt").exists());
}

#[test]
fn corrupt_jvms_download_is_removed_before_extraction() {
    let f = Fixture::new("integrity");
    let log = f.run("-Mode Developer -Tools jvms -Install", false);
    assert!(log.contains("SHA-256"), "{log}");
    assert!(!f.0.join(".winloom").exists());
    assert!(!f.0.join(".better-ai-windows").exists());
    assert!(!fs::read_dir(&f.0)
        .unwrap()
        .flatten()
        .any(|e| e.path().extension().is_some_and(|s| s == "zip")));
}

#[test]
fn preview_explains_missing_winget_without_starting_a_partial_install() {
    let f = Fixture::new("no-winget");
    fs::remove_file(f.0.join("winget.cmd")).unwrap();
    let log = f.run("-Mode Developer -Tools uv", true);
    assert!(log.contains("[missing] uv") && log.contains("WinGet"), "{log}");
    let error = f.run("-Mode Developer -Tools jvms,uv -Install", false);
    assert!(error.contains("WinGet") && !error.contains("SHA-256"), "{error}");
    assert!(!f.0.join(".winloom").exists());
    assert!(!f.0.join(".better-ai-windows").exists());
}

#[test]
fn developer_rules_reuse_the_standard_zone_map_unless_overridden() {
    let f = Fixture::new("from-zone");
    let state = f.0.join(".winloom");
    let zone = f.0.join("workspace");
    let result = Command::new(env!("CARGO_BIN_EXE_wloom"))
        .args(["zone", "init", "--state-dir"])
        .arg(&state)
        .arg("--hot-root")
        .arg(&zone)
        .arg("--cold-root")
        .arg(&zone)
        .args(["--mode", "register-only"])
        .output()
        .unwrap();
    assert!(result.status.success());
    let config = fs::read(state.join("config.json")).unwrap();
    let log = f.run("-Mode Developer -Tools uv -PrintRules", true);
    assert!(log.contains("10_AI_ZONES\\ROOT_MAP.md"), "{log}");
    fs::write(f.0.join("chosen.md"), "").unwrap();
    let log = f.run(
        r#"-Mode Developer -Tools uv -PrintRules -RootMap "$env:USERPROFILE\chosen.md""#,
        true,
    );
    assert!(log.contains("chosen.md") && !log.contains("10_AI_ZONES"), "{log}");
    assert_eq!(fs::read(state.join("config.json")).unwrap(), config);
}

#[test]
fn developer_rules_also_fallback_to_legacy_state_dir() {
    let f = Fixture::new("legacy-zone");
    let legacy_state = f.0.join(".better-ai-windows");
    let zone = f.0.join("workspace");
    let result = Command::new(env!("CARGO_BIN_EXE_wloom"))
        .args(["zone", "init", "--state-dir"])
        .arg(&legacy_state)
        .arg("--hot-root")
        .arg(&zone)
        .arg("--cold-root")
        .arg(&zone)
        .args(["--mode", "register-only"])
        .output()
        .unwrap();
    assert!(result.status.success());
    let log = f.run("-Mode Developer -Tools uv -PrintRules", true);
    assert!(log.contains("10_AI_ZONES\\ROOT_MAP.md"), "legacy state dir fallback failed: {log}");
}

#[test]
fn unsupported_jvms_architecture_stops_other_installs_before_download() {
    let f = Fixture::new("unsupported");
    for arch in ["ARM64", "x86"] {
        let log = f.run_on("-Mode Developer -Tools uv,jvms -Install", false, arch);
        assert!(log.contains("x64 PowerShell") && !log.contains("SHA-256"), "{log}");
        assert!(!f.0.join("calls.txt").exists());
    }
}

#[test]
fn unreadable_saved_map_does_not_block_the_local_tool_draft() {
    let f = Fixture::new("broken-config");
    let state = f.0.join(".winloom");
    fs::create_dir(&state).unwrap();
    let config = state.join("config.json");
    fs::write(&config, "{broken").unwrap();
    fs::write(f.0.join("uv.exe"), "").unwrap();
    let log = f.run("-Mode Developer -Tools uv -PrintRules", true);
    assert!(
        log.contains("uv.exe") && log.contains("config.json") && !log.contains("Local resource map"),
        "{log}"
    );
    assert_eq!(fs::read_to_string(config).unwrap(), "{broken");
}
