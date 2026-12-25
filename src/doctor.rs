//! Read-only environment doctor & before/after comparison report generator (`wloom doctor`).
use crate::util::*;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const GOLDEN_CLIS: [&str; 13] = ["scoop", "es", "rg", "fd", "jq", "fzf", "bat", "7z", "uv", "gh", "pwsh", "git", "zone"];
pub const CORE_CLIS: [&str; 11] = ["git", "rg", "fd", "jq", "fzf", "bat", "7z", "es", "uv", "gh", "pwsh"];
pub const OPTIONAL_CLIS: [&str; 2] = ["scoop", "zone"];

#[cfg(windows)]
mod k32 {
    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetLogicalDrives() -> u32;
        pub fn GetDriveTypeW(lp_root: *const u16) -> u32;
        pub fn GetDiskFreeSpaceExW(dir: *const u16, free_avail: *mut u64, total: *mut u64, total_free: *mut u64) -> i32;
        pub fn GetVolumeInformationW(
            root_path: *const u16,
            vol_name: *mut u16,
            vol_name_size: u32,
            serial: *mut u32,
            max_comp_len: *mut u32,
            fs_flags: *mut u32,
            fs_name: *mut u16,
            fs_name_size: u32,
        ) -> i32;
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn disk_usage(root: &str) -> Option<(u64, u64)> {
    #[cfg(windows)]
    unsafe {
        let w = wide(root);
        let mut free = 0u64;
        let mut total = 0u64;
        let mut total_free = 0u64;
        if k32::GetDiskFreeSpaceExW(w.as_ptr(), &mut free, &mut total, &mut total_free) != 0 && total > 0 {
            return Some((total, free));
        }
    }
    let _ = root;
    None
}

fn volume_filesystem(root: &str) -> String {
    #[cfg(windows)]
    unsafe {
        let w = wide(root);
        let mut fs_buf = [0u16; 32];
        let ok = k32::GetVolumeInformationW(
            w.as_ptr(),
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            fs_buf.as_mut_ptr(),
            fs_buf.len() as u32,
        );
        if ok != 0 {
            let end = fs_buf.iter().position(|&c| c == 0).unwrap_or(fs_buf.len());
            let name = String::from_utf16_lossy(&fs_buf[..end]).trim().to_string();
            if !name.is_empty() {
                return name;
            }
        }
    }
    let _ = root;
    "NTFS".to_string()
}

fn round1(bytes: u64) -> f64 {
    let gb = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    (gb * 10.0).round() / 10.0
}

/// Fixed logical drives with letter / total_gb / free_gb / fs.
pub fn detect_drives() -> Vec<Value> {
    let mut drives = Vec::new();
    #[cfg(windows)]
    unsafe {
        let mask = k32::GetLogicalDrives();
        for idx in 0..26u32 {
            if mask & (1 << idx) == 0 {
                continue;
            }
            let letter = (b'A' + idx as u8) as char;
            let root = format!("{letter}:\\");
            let w = wide(&root);
            if k32::GetDriveTypeW(w.as_ptr()) != 3 {
                continue; // DRIVE_FIXED only
            }
            if let Some((total, free)) = disk_usage(&root) {
                let fs_name = volume_filesystem(&root);
                drives.push(json!({
                    "letter": letter.to_string(),
                    "total_gb": round1(total),
                    "free_gb": round1(free),
                    "fs": fs_name,
                }));
            }
        }
    }
    if drives.is_empty() {
        let home = home_dir();
        let root = home.to_string_lossy().to_string();
        if let Some((total, free)) = disk_usage(&root) {
            drives.push(json!({"letter": "C", "total_gb": round1(total), "free_gb": round1(free), "fs": "NTFS"}));
        } else {
            drives.push(json!({"letter": "C", "total_gb": 0.0, "free_gb": 0.0, "fs": "NTFS"}));
        }
    }
    drives
}

pub fn detect_installed_apps() -> Value {
    let mut everything = false;
    let mut quicklook = false;
    let mut powertoys = false;
    let bases = [
        r"HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall",
        r"HKLM\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall",
    ];
    for base in bases {
        for name in reg_find_values(base, "DisplayName") {
            let low = name.to_lowercase();
            if low.contains("everything") {
                everything = true;
            }
            if low.contains("quicklook") {
                quicklook = true;
            }
            if low.contains("powertoys") {
                powertoys = true;
            }
        }
    }
    let scoop_root = std::env::var_os("SCOOP")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join("scoop"));
    if scoop_root.join("apps").join("everything").join("current").exists() {
        everything = true;
    }
    if scoop_root.join("apps").join("quicklook").join("current").exists() {
        quicklook = true;
    }
    if which("es").is_some() || which("Everything").is_some() {
        everything = true;
    }
    json!({"everything": everything, "quicklook": quicklook, "powertoys": powertoys})
}

fn run_es_result_count(es: &Path, extra_args: &[&str], timeout_ms: u64) -> Option<u64> {
    let mut cmd = Command::new(es);
    cmd.args(extra_args)
        .arg("-get-result-count")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = cmd.spawn().ok()?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if start.elapsed() > Duration::from_millis(timeout_ms) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(35));
            }
            Err(_) => break,
        }
    }
    let out = child.wait_with_output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout).trim().parse::<u64>().ok()
}

/// Actively probe `es -get-result-count`, falling back to `-instance 1.5a` for Everything 1.5 Alpha.
pub fn probe_everything_ipc(timeout_ms: u64) -> Value {
    let Some(es) = which("es") else {
        return json!({
            "installed": false,
            "ipc_ready": false,
            "instance": Value::Null,
            "indexed_count": Value::Null,
            "status": "missing",
            "hint": "",
        });
    };
    if let Some(n) = run_es_result_count(&es, &[], timeout_ms) {
        return json!({
            "installed": true,
            "ipc_ready": true,
            "instance": "default",
            "indexed_count": n,
            "status": "ready",
            "hint": "",
        });
    }
    if let Some(n) = run_es_result_count(&es, &["-instance", "1.5a"], timeout_ms.min(1000)) {
        return json!({
            "installed": true,
            "ipc_ready": true,
            "instance": "1.5a",
            "indexed_count": n,
            "status": "ready_15a",
            "hint": "Everything 1.5a responded on '-instance 1.5a'. Run `es -instance 1.5a -save-settings` so bare `es` connects automatically.",
        });
    }
    json!({
        "installed": true,
        "ipc_ready": false,
        "instance": Value::Null,
        "indexed_count": Value::Null,
        "status": "ipc_not_ready",
        "hint": "Everything IPC not ready (start Everything tray client, or check Everything 1.5 instance settings).",
    })
}

pub fn detect_agents(home: &Path) -> Value {
    let has = |p: &str| home.join(p).exists();
    json!({
        "claude": has(".claude"),
        "antigravity": home.join(".gemini").join("antigravity").exists(),
        "gemini": has(".gemini"),
        "codex": has(".codex"),
        "cursor": has(".cursor"),
        "windsurf": home.join(".codeium").join("windsurf").exists(),
        "cline": has(".cline"),
        "dsh": has(".dsh"),
    })
}

pub fn detect_rule_managers(home: &Path) -> Value {
    let rulesync = which("rulesync").is_some()
        || home.join(".config").join("rulesync").exists()
        || home.join(".rulesync").exists();
    json!({"rulesync": rulesync})
}

fn is_store_python_stub(path: &str) -> bool {
    path.replace('/', "\\").to_lowercase().contains("\\microsoft\\windowsapps\\python")
}

fn real_python() -> String {
    for name in ["python", "python3", "py"] {
        if let Some(p) = which(name) {
            let s = p.to_string_lossy().to_string();
            if !is_store_python_stub(&s) {
                return s;
            }
        }
    }
    String::new()
}

fn git_bool_config(key: &str) -> Option<bool> {
    let git = which("git")?;
    let out = Command::new(git)
        .args(["config", "--bool", "--get", key])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    match String::from_utf8_lossy(&out.stdout).trim() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn ps_execution_policy_ready() -> bool {
    for hive in [
        r"HKCU\SOFTWARE\Microsoft\PowerShell\1\ShellIds\Microsoft.PowerShell",
        r"HKLM\SOFTWARE\Microsoft\PowerShell\1\ShellIds\Microsoft.PowerShell",
    ] {
        if let Some(val) = reg_value(hive, "ExecutionPolicy") {
            let low = val.trim().to_lowercase();
            return matches!(low.as_str(), "remotesigned" | "unrestricted" | "bypass");
        }
    }
    false
}

fn wsl_settings(text: &str) -> Value {
    let mut section = String::new();
    let mut settings = json!({"mirrored":false,"dnsTunneling":false,"autoMemoryReclaim":false,"sparseVhd":false});
    for line in text.trim_start_matches('\u{feff}').lines() {
        let clean = line.split(['#', ';']).next().unwrap_or_default().trim().to_ascii_lowercase();
        if clean.starts_with('[') {
            section = clean;
        } else if let Some((key, value)) = clean.split_once('=') {
            let value = value.trim();
            match (section.as_str(), key.trim()) {
                ("[wsl2]", "networkingmode") => settings["mirrored"] = json!(value == "mirrored"),
                ("[wsl2]", "dnstunneling") => settings["dnsTunneling"] = json!(value == "true"),
                ("[experimental]", "automemoryreclaim") => settings["autoMemoryReclaim"] = json!(matches!(value,"gradual" | "dropcache")),
                ("[experimental]", "sparsevhd") => settings["sparseVhd"] = json!(value == "true"),
                _ => {}
            }
        }
    }
    settings
}

fn linux_bridge(home: &Path) -> Value {
    let file = home.join(".wslconfig");
    let settings = wsl_settings(&fs::read_to_string(&file).unwrap_or_default());
    let sudo = r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Sudo";
    let enabled = parse_reg_dword(reg_value(sudo, "Enabled"));
    let mode = match reg_value(sudo, "OperationsMode").map(|v| parse_reg_dword(Some(v))).unwrap_or(enabled) {
        1 => "forceNewWindow", 2 => "disableInput", 3 => "normal/inline", _ => "unknown",
    };
    let running = Command::new("sc.exe").args(["query", "ssh-agent"]).output().is_ok_and(|out| {
        out.status.success() && String::from_utf8_lossy(&out.stdout).lines().any(|line| {
            line.split_once(':').is_some_and(|(_, v)| v.split_whitespace().next() == Some("4"))
        })
    });
    json!({"native_sudo_enabled":enabled>0,"native_sudo_mode":mode,"ssh_agent_running":running,
        "wsl_installed":which("wsl.exe").is_some(),"wslconfig_path":file,
        "optimized":settings.as_object().unwrap().values().all(|v|v == true),"wslconfig":settings})
}

#[test]
fn wsl_checks_sections_and_comments() {
    let s = wsl_settings("[WSL2]\nnetworkingMode = mirrored # active\nsparseVhd=true\n[experimental]\nautoMemoryReclaim=gradual");
    assert_eq!(s["mirrored"], true);
    assert_eq!(s["sparseVhd"], false);
    assert_eq!(s["autoMemoryReclaim"], true);
}

pub fn collect_snapshot(state_dir: &Path) -> Value {
    let home = home_dir();
    let mut cfg = Value::Object(Default::default());
    if let Some(text) = read_text_lossy(&state_dir.join("config.json")) {
        if let Ok(v) = serde_json::from_str::<Value>(&text) {
            cfg = v;
        }
    }
    let dev_mode = parse_reg_dword(reg_value(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock", "AllowDevelopmentWithoutDevLicense"));
    let long_paths = parse_reg_dword(reg_value(r"HKLM\SYSTEM\CurrentControlSet\Control\FileSystem", "LongPathsEnabled"));
    let acp = reg_value(r"HKLM\SYSTEM\CurrentControlSet\Control\Nls\CodePage", "ACP").unwrap_or_else(|| "unknown".into());
    let py_exe = real_python();
    let git_longpaths = git_bool_config("core.longpaths").unwrap_or(false);
    let git_quotepath_off = git_bool_config("core.quotepath").map(|v| !v).unwrap_or(false);
    let ps_exec_ok = ps_execution_policy_ready();

    let mut cli = serde_json::Map::new();
    for name in GOLDEN_CLIS {
        let mut found = which(name).is_some();
        if !found && name == "uv" {
            found = home.join(".local").join("bin").join("uv.exe").is_file();
        }
        cli.insert(name.to_string(), Value::Bool(found));
    }

    let core_missing: Vec<String> = CORE_CLIS
        .iter()
        .filter(|&&k| !cli.get(k).and_then(|v| v.as_bool()).unwrap_or(false))
        .map(|k| (*k).to_string())
        .collect();
    let optional_missing: Vec<String> = OPTIONAL_CLIS
        .iter()
        .filter(|&&k| !cli.get(k).and_then(|v| v.as_bool()).unwrap_or(false))
        .map(|k| (*k).to_string())
        .collect();

    let root_map = cfg.get("root_map").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let mut xdg = json!({});
    for name in crate::xdg::KEYS {
        xdg[name] = json!(std::env::var_os(name).is_some_and(|v| !v.is_empty())
            || reg_value(r"HKCU\Environment", name).is_some_and(|v| !v.is_empty()));
    }
    let wloom_on_path = which("wloom").is_some();

    let cur = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let release = reg_value(cur, "DisplayVersion").unwrap_or_default();
    let version = reg_value(cur, "CurrentBuild").unwrap_or_default();

    json!({
        "timestamp": chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string(),
        "xdg": xdg,
        "linux_bridge": linux_bridge(&home),
        "os": {"system": "Windows", "release": release, "version": version},
        "drives": detect_drives(),
        "os_flags": {
            "dev_mode": dev_mode == 1,
            "long_paths": long_paths == 1,
            "acp": acp,
            "python_utf8": std::env::var("PYTHONUTF8").map(|v| v == "1").unwrap_or(false),
            "real_python": !py_exe.is_empty(),
            "ps_exec_policy_ok": ps_exec_ok,
            "git_longpaths": git_longpaths,
            "git_quotepath_off": git_quotepath_off,
            "wloom_on_path": wloom_on_path,
        },
        "cli": Value::Object(cli),
        "cli_summary": {
            "core_total": CORE_CLIS.len(),
            "core_ready": CORE_CLIS.len() - core_missing.len(),
            "core_missing": core_missing,
            "optional_missing": optional_missing,
        },
        "apps": detect_installed_apps(),
        "everything_ipc": probe_everything_ipc(2000),
        "agents": detect_agents(&home),
        "rule_managers": detect_rule_managers(&home),
        "zones": {"configured": !root_map.is_empty() && Path::new(&root_map).exists(), "root_map": root_map},
    })
}

fn yn(v: bool) -> &'static str {
    if v { "ON" } else { "OFF" }
}

fn fmt_thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn fmt_everything_status(snap: &Value) -> String {
    let installed = snap.pointer("/apps/everything").and_then(|v| v.as_bool()).unwrap_or(false);
    let Some(ipc) = snap.get("everything_ipc").filter(|v| v.is_object()) else {
        return yn(installed).to_string();
    };
    let ready = ipc.get("ipc_ready").and_then(|v| v.as_bool()).unwrap_or(false);
    let status = ipc.get("status").and_then(|v| v.as_str()).unwrap_or("");
    if ready {
        let suffix = if status == "ready_15a" { " [1.5a instance]" } else { "" };
        return match ipc.get("indexed_count").and_then(|v| v.as_u64()) {
            Some(n) => format!("ON (IPC ready{suffix}, {} items)", fmt_thousands(n)),
            None => format!("ON (IPC ready{suffix})"),
        };
    }
    let ipc_installed = ipc.get("installed").and_then(|v| v.as_bool()).unwrap_or(false);
    if installed || ipc_installed {
        return "INSTALLED (IPC not ready)".to_string();
    }
    "OFF".to_string()
}

pub fn build_prescriptions(snap: &Value) -> Vec<String> {
    let mut tips = Vec::new();
    let flag = |p: &str| snap.pointer(p).and_then(|v| v.as_bool()).unwrap_or(false);

    if !flag("/os_flags/wloom_on_path") {
        tips.push("Run `wloom self-install` to register `wloom` and `zone` on your User PATH.".into());
    }
    if !flag("/os_flags/python_utf8") || !flag("/os_flags/git_longpaths") || !flag("/os_flags/git_quotepath_off") || !flag("/os_flags/ps_exec_policy_ok") {
        tips.push("Run `powershell -ExecutionPolicy Bypass -File scripts/modules/03-os-unlock.ps1` to unlock UTF-8 profiles, Git long/UTF-8 paths, and RemoteSigned ExecutionPolicy.".into());
    }
    if !flag("/os_flags/dev_mode") || !flag("/os_flags/long_paths") {
        tips.push("Run the generated `run-admin-unlock.ps1` once as Administrator to enable Windows Developer Mode & Win32 Long Paths.".into());
    }
    let core_missing: Vec<String> = snap
        .pointer("/cli_summary/core_missing")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default();
    if !core_missing.is_empty() {
        tips.push(format!(
            "Missing core CLIs ({}): inspect/install via `wloom tools --all` or `scripts/modules/01-cli-scoop.ps1`.",
            core_missing.join(", ")
        ));
    }
    let ev_status = snap.pointer("/everything_ipc/status").and_then(|v| v.as_str()).unwrap_or("");
    if ev_status == "ready_15a" {
        tips.push("Everything 1.5a uses named instance `1.5a`: run `es -instance 1.5a -save-settings` so bare `es` queries work directly.".into());
    } else if ev_status == "ipc_not_ready" || ev_status == "missing" {
        tips.push("Enable millisecond NTFS search: run `powershell -ExecutionPolicy Bypass -File scripts/modules/02-search-everything.ps1 -Autostart`.".into());
    }
    if !flag("/zones/configured") {
        tips.push("Register an asset map: `wloom zone adopt <path-to-ROOT_MAP.md>` (reuse existing) or `wloom zone init --mode register-only`.".into());
    }
    if snap["xdg"].as_object().is_some_and(|vars| vars.values().any(|v| v == false)) {
        tips.push("Preview missing XDG locations with `wloom xdg --dry-run`.".into());
    }
    if flag("/linux_bridge/wsl_installed") && !flag("/linux_bridge/optimized") {
        tips.push("Review WSL settings with `scripts/modules/09-wsl-bridge.ps1 -DryRun`.".into());
    }
    tips
}

pub fn render_comparison_markdown(before: &Value, after: &Value) -> String {
    let b_flags = before.get("os_flags").cloned().unwrap_or(Value::Null);
    let a_flags = after.get("os_flags").cloned().unwrap_or(Value::Null);
    let b_cli = before.get("cli").cloned().unwrap_or(Value::Null);
    let a_cli = after.get("cli").cloned().unwrap_or(Value::Null);
    let b_apps = before.get("apps").cloned().unwrap_or(Value::Null);
    let a_apps = after.get("apps").cloned().unwrap_or(Value::Null);
    let bf = |k: &str| b_flags.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
    let af = |k: &str| a_flags.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
    let cli_names = |v: &Value| -> Vec<String> {
        v.as_object().map(|m| m.iter().filter(|(_, x)| x.as_bool().unwrap_or(false)).map(|(k, _)| k.clone()).collect()).unwrap_or_default()
    };
    let b_cli_ok = cli_names(&b_cli);
    let a_cli_ok = cli_names(&a_cli);
    let total = a_cli.as_object().map(|m| m.len()).unwrap_or(0);
    let newly: Vec<String> = a_cli_ok.iter().filter(|k| !b_cli.get(k.as_str()).and_then(|v| v.as_bool()).unwrap_or(false)).cloned().collect();
    let agents: Vec<String> = after.get("agents").and_then(|v| v.as_object()).map(|m| m.iter().filter(|(_, x)| x.as_bool().unwrap_or(false)).map(|(k, _)| format!("`{k}`")).collect()).unwrap_or_default();
    let agents_line = if agents.is_empty() { "(none detected)".to_string() } else { agents.join(", ") };
    let ts = |v: &Value| v.get("timestamp").and_then(|x| x.as_str()).unwrap_or("N/A").to_string();
    let os_sys = after.pointer("/os/system").and_then(|x| x.as_str()).unwrap_or("Windows");
    let os_rel = after.pointer("/os/release").and_then(|x| x.as_str()).unwrap_or("");
    let lines = vec![
        "# WinLoom (经纬) — Upgrade Comparison Report".to_string(),
        String::new(),
        format!("- **Before Snapshot**: `{}`", ts(before)),
        format!("- **After Snapshot**: `{}`", ts(after)),
        format!("- **OS**: `{} {}`", os_sys, os_rel),
        String::new(),
        "## Before vs. After".to_string(),
        String::new(),
        "| Dimension | Before | After |".to_string(),
        "|---|---|---|".to_string(),
        format!("| Developer Mode (开发者模式) | {} | {} |", yn(bf("dev_mode")), yn(af("dev_mode"))),
        format!("| Win32 Long Paths (长路径) | {} | {} |", yn(bf("long_paths")), yn(af("long_paths"))),
        format!("| Python UTF-8 (`PYTHONUTF8=1`) | {} | {} |", yn(bf("python_utf8")), yn(af("python_utf8"))),
        format!("| Git Long & UTF-8 Paths | {} | {} |", yn(bf("git_longpaths") && bf("git_quotepath_off")), yn(af("git_longpaths") && af("git_quotepath_off"))),
        format!("| Golden CLI Ready | {}/{} | {}/{} (Added: {}) |", b_cli_ok.len(), total, a_cli_ok.len(), total, if newly.is_empty() { "None".to_string() } else { newly.join(", ") }),
        format!("| Everything + `es` Search | {} | {} |", fmt_everything_status(before), fmt_everything_status(after)),
        format!("| QuickLook Space Preview | {} | {} |", yn(b_apps.get("quicklook").and_then(|v| v.as_bool()).unwrap_or(false)), yn(a_apps.get("quicklook").and_then(|v| v.as_bool()).unwrap_or(false))),
        format!("| Microsoft PowerToys | {} | {} |", yn(b_apps.get("powertoys").and_then(|v| v.as_bool()).unwrap_or(false)), yn(a_apps.get("powertoys").and_then(|v| v.as_bool()).unwrap_or(false))),
        format!("| Block-Zone Asset Map (`zone`) | {} | {} |", yn(before.pointer("/zones/configured").and_then(|v| v.as_bool()).unwrap_or(false)), yn(after.pointer("/zones/configured").and_then(|v| v.as_bool()).unwrap_or(false))),
        String::new(),
        "## Detected Coding Agents".to_string(),
        String::new(),
        agents_line,
        String::new(),
        "---".to_string(),
        "*Generated by [WinLoom (经纬)](https://github.com/Koala-No/WinLoom) — Maintained by Koala-No.*".to_string(),
        String::new(),
    ];
    lines.join("\n")
}

fn arg_val(args: &[String], i: &mut usize) -> Option<String> {
    if *i + 1 < args.len() {
        *i += 1;
        Some(args[*i].clone())
    } else {
        None
    }
}

/// `wloom doctor [--json] [--save-before] [--save-after] [--report PATH] [--state-dir DIR]`
pub fn run(args: &[String]) -> i32 {
    let mut as_json = false;
    let mut save_before = false;
    let mut save_after = false;
    let mut report = String::new();
    let mut state_dir: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => as_json = true,
            "--save-before" => save_before = true,
            "--save-after" => save_after = true,
            "--report" => report = arg_val(args, &mut i).unwrap_or_default(),
            "--state-dir" => state_dir = arg_val(args, &mut i).map(PathBuf::from),
            other => {
                eprintln!("[warn] doctor: unknown argument {other}");
            }
        }
        i += 1;
    }
    let state = state_dir
        .map(|p| std::path::absolute(&p).unwrap_or(p))
        .unwrap_or_else(default_state_dir);
    let snap = collect_snapshot(&state);
    let snap_dir = state.join("snapshots");

    if save_before {
        let _ = fs::create_dir_all(&snap_dir);
        let _ = fs::write(snap_dir.join("before.json"), serde_json::to_string_pretty(&snap).unwrap_or_default());
    }
    if save_after {
        let _ = fs::create_dir_all(&snap_dir);
        let _ = fs::write(snap_dir.join("after.json"), serde_json::to_string_pretty(&snap).unwrap_or_default());
    }
    if !report.is_empty() {
        let before = read_text_lossy(&snap_dir.join("before.json"))
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .unwrap_or_else(|| snap.clone());
        let md = render_comparison_markdown(&before, &snap);
        let out = PathBuf::from(&report);
        if let Some(parent) = out.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&out, md);
    }

    if as_json {
        println!("{}", serde_json::to_string_pretty(&snap).unwrap_or_default());
    } else {
        let flags = snap.get("os_flags").cloned().unwrap_or(Value::Null);
        let flag = |k: &str| flags.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
        println!("=== WinLoom (经纬) Doctor v{} ===", env!("CARGO_PKG_VERSION"));
        let xdg_b = |k: &str| snap["xdg"].get(k).and_then(|v| v.as_bool()).unwrap_or(false);
        println!(
            "XDG        : CONFIG={} | DATA={} | CACHE={}",
            yn(xdg_b("XDG_CONFIG_HOME")),
            yn(xdg_b("XDG_DATA_HOME")),
            yn(xdg_b("XDG_CACHE_HOME"))
        );
        let bridge = &snap["linux_bridge"];
        let sudo_on = bridge["native_sudo_enabled"].as_bool().unwrap_or(false);
        let sudo_mode = bridge["native_sudo_mode"].as_str().unwrap_or("unknown");
        let ssh_on = bridge["ssh_agent_running"].as_bool().unwrap_or(false);
        let wsl_on = bridge["wsl_installed"].as_bool().unwrap_or(false);
        let wsl_opt = bridge["optimized"].as_bool().unwrap_or(false);
        let wsl_label = if !wsl_on {
            "OFF"
        } else if wsl_opt {
            "ON (optimized)"
        } else {
            "ON (unoptimized)"
        };
        println!(
            "Linux      : Sudo={}{} | ssh-agent={} | WSL={}",
            yn(sudo_on),
            if sudo_on { format!(" ({sudo_mode})") } else { String::new() },
            yn(ssh_on),
            wsl_label
        );
        let drive_parts: Vec<String> = snap
            .get("drives")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .map(|d| {
                        let fs_s = d.get("fs").and_then(|x| x.as_str()).unwrap_or("NTFS");
                        let fs_label = if fs_s.eq_ignore_ascii_case("ReFS") { "ReFS DevDrive" } else { fs_s };
                        format!(
                            "{}: ({}G free, {})",
                            d.get("letter").and_then(|x| x.as_str()).unwrap_or("?"),
                            d.get("free_gb").and_then(|x| x.as_f64()).unwrap_or(0.0),
                            fs_label
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        println!("Drives     : {}", drive_parts.join(", "));
        println!(
            "OS Flags   : DevMode={} | LongPaths={} | PYTHONUTF8={} | PSExecPolicy={}",
            yn(flag("dev_mode")),
            yn(flag("long_paths")),
            yn(flag("python_utf8")),
            yn(flag("ps_exec_policy_ok"))
        );
        println!(
            "Git Flags  : core.longpaths={} | UTF8Paths(quotepath=false)={}",
            yn(flag("git_longpaths")),
            yn(flag("git_quotepath_off"))
        );

        let core_ready = snap.pointer("/cli_summary/core_ready").and_then(|v| v.as_u64()).unwrap_or(0);
        let core_total = snap.pointer("/cli_summary/core_total").and_then(|v| v.as_u64()).unwrap_or(11);
        let core_missing: Vec<String> = snap
            .pointer("/cli_summary/core_missing")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();
        let opt_missing: Vec<String> = snap
            .pointer("/cli_summary/optional_missing")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();
        let core_note = if core_missing.is_empty() {
            String::new()
        } else {
            format!(" — missing: {}", core_missing.join(", "))
        };
        let opt_note = if opt_missing.is_empty() {
            " | optional: scoop, zone ready".to_string()
        } else {
            format!(" | optional not enabled: {}", opt_missing.join(", "))
        };
        println!("Core CLIs  : {core_ready}/{core_total} ready{core_note}{opt_note}");

        let apps = snap.get("apps").cloned().unwrap_or(Value::Null);
        let app_parts: Vec<String> = apps
            .as_object()
            .map(|m| m.iter().map(|(k, v)| format!("{}={}", k, yn(v.as_bool().unwrap_or(false)))).collect())
            .unwrap_or_default();
        println!("Apps       : {}", app_parts.join(" | "));
        let ipc = snap.get("everything_ipc").cloned().unwrap_or(Value::Null);
        match ipc.get("status").and_then(|v| v.as_str()).unwrap_or("") {
            "ipc_not_ready" => println!("Everything : IPC NOT READY — {}", ipc.get("hint").and_then(|v| v.as_str()).unwrap_or("")),
            "ready_15a" => println!(
                "Everything : IPC ready via 1.5a instance ({} indexed items)",
                fmt_thousands(ipc.get("indexed_count").and_then(|v| v.as_u64()).unwrap_or(0))
            ),
            "ready" => println!(
                "Everything : IPC ready ({} indexed items)",
                fmt_thousands(ipc.get("indexed_count").and_then(|v| v.as_u64()).unwrap_or(0))
            ),
            _ => println!("Everything : OFF"),
        }
        let agents: Vec<String> = snap
            .get("agents")
            .and_then(|v| v.as_object())
            .map(|m| m.iter().filter(|(_, x)| x.as_bool().unwrap_or(false)).map(|(k, _)| k.clone()).collect())
            .unwrap_or_default();
        let rulesync_tag = if snap.pointer("/rule_managers/rulesync").and_then(|v| v.as_bool()).unwrap_or(false) {
            " [Rulesync active]"
        } else {
            ""
        };
        println!(
            "Agents     : {}{}",
            if agents.is_empty() { "none".to_string() } else { agents.join(", ") },
            rulesync_tag
        );
        let z_ok = snap.pointer("/zones/configured").and_then(|v| v.as_bool()).unwrap_or(false);
        let z_map = snap.pointer("/zones/root_map").and_then(|v| v.as_str()).unwrap_or("");
        println!("Asset Map  : {}", if z_ok { z_map } else { "not configured" });

        let tips = build_prescriptions(&snap);
        if !tips.is_empty() {
            println!("\nSuggested Next Steps:");
            for (idx, tip) in tips.iter().enumerate() {
                println!("  {}. {}", idx + 1, tip);
            }
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_stub_detection() {
        assert!(is_store_python_stub(r"C:\Users\<user>\AppData\Local\Microsoft\WindowsApps\python.exe"));
        assert!(!is_store_python_stub(r"C:\Python311\python.exe"));
    }

    #[test]
    fn thousands_formatting() {
        assert_eq!(fmt_thousands(0), "0");
        assert_eq!(fmt_thousands(999), "999");
        assert_eq!(fmt_thousands(1000), "1,000");
        assert_eq!(fmt_thousands(2744250), "2,744,250");
    }

    #[test]
    fn detect_agents_distinguishes_antigravity_and_windsurf() {
        let base = std::env::temp_dir().join(format!("wloom-doc-agents-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join(".gemini").join("antigravity")).unwrap();
        fs::create_dir_all(base.join(".codeium").join("windsurf")).unwrap();
        let a = detect_agents(&base);
        assert_eq!(a["antigravity"], json!(true));
        assert_eq!(a["gemini"], json!(true));
        assert_eq!(a["windsurf"], json!(true));
        assert_eq!(a["claude"], json!(false));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn comparison_markdown_shows_deltas() {
        let before = json!({
            "timestamp": "2026-12-19T10:00:00", "os": {"system": "Windows", "release": "25H2"},
            "os_flags": {"dev_mode": false, "long_paths": false, "python_utf8": false, "git_longpaths": false, "git_quotepath_off": false},
            "cli": {"frp": false, "git": true, "rg": false},
            "apps": {"everything": false, "quicklook": false, "powertoys": false},
            "everything_ipc": {"installed": false, "ipc_ready": false, "status": "missing"},
            "agents": {"dsh": true}, "zones": {"configured": false}
        });
        let after = json!({
            "timestamp": "2026-12-19T11:00:00", "os": {"system": "Windows", "release": "25H2"},
            "os_flags": {"dev_mode": true, "long_paths": true, "python_utf8": true, "git_longpaths": true, "git_quotepath_off": true},
            "cli": {"frp": true, "git": true, "rg": true},
            "apps": {"everything": true, "quicklook": true, "powertoys": true},
            "everything_ipc": {"installed": true, "ipc_ready": true, "indexed_count": 2744250, "status": "ready"},
            "agents": {"claude": true, "dsh": true}, "zones": {"configured": true}
        });
        let md = render_comparison_markdown(&before, &after);
        assert!(md.contains("WinLoom (经纬)"));
        assert!(md.contains("| Developer Mode (开发者模式) | OFF | ON |"));
        assert!(md.contains("| Git Long & UTF-8 Paths | OFF | ON |"));
        assert!(md.contains("ON (IPC ready, 2,744,250 items)"));
        assert!(md.contains("Added: frp, rg"));
        assert!(md.contains("Golden CLI Ready | 1/3 | 3/3"));
        assert!(md.contains("`claude`, `dsh`"));
    }
}
