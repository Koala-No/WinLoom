//! Zero-UAC user-space installer (`wloom self-install`) for persistent PATH access & shims.
use crate::util::*;
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
pub(crate) mod win_env {
    #[link(name = "user32")]
    extern "system" {
        pub fn SendMessageTimeoutW(
            hwnd: isize,
            msg: u32,
            wparam: usize,
            lparam: *const u16,
            flags: u32,
            timeout: u32,
            result: *mut usize,
        ) -> isize;
    }

    pub fn broadcast_environment_change() {
        let env_wide: Vec<u16> = "Environment".encode_utf16().chain(std::iter::once(0)).collect();
        let mut res = 0usize;
        unsafe {
            // HWND_BROADCAST = 0xFFFF, WM_SETTINGCHANGE = 0x001A, SMTO_ABORTIFHUNG = 0x0002
            let _ = SendMessageTimeoutW(0xFFFF, 0x001A, 0, env_wide.as_ptr(), 0x0002, 1000, &mut res);
        }
    }
}

fn norm_path_entry(s: &str) -> String {
    s.trim().trim_matches('"').replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

pub fn add_dir_to_path_string(existing: &str, dir: &str) -> (String, bool) {
    let target_norm = norm_path_entry(dir);
    if target_norm.is_empty() {
        return (existing.to_string(), false);
    }
    let parts: Vec<&str> = existing.split(';').filter(|p| !p.trim().is_empty()).collect();
    if parts.iter().any(|p| norm_path_entry(p) == target_norm) {
        return (existing.to_string(), false);
    }
    let mut out: Vec<String> = parts.into_iter().map(|s| s.to_string()).collect();
    out.push(dir.trim().trim_end_matches('\\').to_string());
    (out.join(";"), true)
}

pub fn remove_dir_from_path_string(existing: &str, dir: &str) -> (String, bool) {
    let target_norm = norm_path_entry(dir);
    let mut changed = false;
    let mut kept = Vec::new();
    for part in existing.split(';') {
        if part.trim().is_empty() {
            continue;
        }
        if norm_path_entry(part) == target_norm {
            changed = true;
        } else {
            kept.push(part.to_string());
        }
    }
    (kept.join(";"), changed)
}

fn update_hkcu_path(bin_dir: &Path, remove: bool) -> Result<bool, String> {
    let dir_str = bin_dir.to_string_lossy().to_string();
    let (reg_type, current) = reg_value_typed(r"HKCU\Environment", "Path")
        .unwrap_or_else(|| ("REG_EXPAND_SZ".to_string(), String::new()));
    let (updated, changed) = if remove {
        remove_dir_from_path_string(&current, &dir_str)
    } else {
        add_dir_to_path_string(&current, &dir_str)
    };
    if !changed {
        return Ok(false);
    }
    let ty = if reg_type.to_uppercase().contains("EXPAND") { "REG_EXPAND_SZ" } else { "REG_SZ" };
    let status = Command::new("reg")
        .args(["add", r"HKCU\Environment", "/v", "Path", "/t", ty, "/d", &updated, "/f"])
        .status()
        .map_err(|e| format!("failed to invoke reg.exe: {e}"))?;
    if !status.success() {
        return Err("reg add HKCU\\Environment\\Path returned non-zero status".into());
    }
    #[cfg(windows)]
    win_env::broadcast_environment_change();
    Ok(true)
}

fn same_file_path(a: &Path, b: &Path) -> bool {
    let ca = fs::canonicalize(a).unwrap_or_else(|_| a.to_path_buf());
    let cb = fs::canonicalize(b).unwrap_or_else(|_| b.to_path_buf());
    norm_path_entry(&ca.to_string_lossy()) == norm_path_entry(&cb.to_string_lossy())
}

pub fn install_to_dir(
    src_exe: &Path,
    bin_dir: &Path,
    compat_baw: bool,
    touch_user_path: bool,
    dry_run: bool,
) -> Result<serde_json::Value, String> {
    let bin_dir = std::path::absolute(bin_dir).unwrap_or_else(|_| bin_dir.to_path_buf());
    let dst_exe = bin_dir.join("wloom.exe");
    let zone_shim = bin_dir.join("zone.cmd");
    let baw_shim = bin_dir.join("baw.cmd");

    let mut shims = vec![zone_shim.to_string_lossy().to_string()];
    if compat_baw {
        shims.push(baw_shim.to_string_lossy().to_string());
    }

    if dry_run {
        return Ok(json!({
            "dry_run": true,
            "action": "install",
            "bin_dir": bin_dir.to_string_lossy(),
            "installed_exe": dst_exe.to_string_lossy(),
            "shims": shims,
            "path_updated": false,
        }));
    }

    fs::create_dir_all(&bin_dir).map_err(|e| format!("create {}: {e}", bin_dir.display()))?;
    if !same_file_path(src_exe, &dst_exe) {
        fs::copy(src_exe, &dst_exe).map_err(|e| format!("copy {} -> {}: {e}", src_exe.display(), dst_exe.display()))?;
    }

    let zone_cmd = "@echo off\r\nchcp 65001 >nul\r\n\"%~dp0wloom.exe\" zone %*\r\n";
    fs::write(&zone_shim, zone_cmd).map_err(|e| format!("write {}: {e}", zone_shim.display()))?;

    if compat_baw {
        let baw_cmd = "@echo off\r\n\"%~dp0wloom.exe\" %*\r\n";
        fs::write(&baw_shim, baw_cmd).map_err(|e| format!("write {}: {e}", baw_shim.display()))?;
    }

    let path_updated = if touch_user_path { update_hkcu_path(&bin_dir, false)? } else { false };

    Ok(json!({
        "dry_run": false,
        "action": "install",
        "bin_dir": bin_dir.to_string_lossy(),
        "installed_exe": dst_exe.to_string_lossy(),
        "shims": shims,
        "path_updated": path_updated,
    }))
}

pub fn uninstall_from_dir(
    cur_exe: &Path,
    bin_dir: &Path,
    touch_user_path: bool,
    dry_run: bool,
) -> Result<serde_json::Value, String> {
    let bin_dir = std::path::absolute(bin_dir).unwrap_or_else(|_| bin_dir.to_path_buf());
    let dst_exe = bin_dir.join("wloom.exe");
    let zone_shim = bin_dir.join("zone.cmd");
    let baw_shim = bin_dir.join("baw.cmd");

    if dry_run {
        return Ok(json!({
            "dry_run": true,
            "action": "uninstall",
            "bin_dir": bin_dir.to_string_lossy(),
        }));
    }

    let path_updated = if touch_user_path { update_hkcu_path(&bin_dir, true)? } else { false };
    let mut removed = Vec::new();
    for p in [&zone_shim, &baw_shim] {
        if p.is_file() && fs::remove_file(p).is_ok() {
            removed.push(p.to_string_lossy().to_string());
        }
    }
    let mut exe_locked = false;
    if dst_exe.is_file() {
        if same_file_path(cur_exe, &dst_exe) || fs::remove_file(&dst_exe).is_err() {
            exe_locked = true;
        } else {
            removed.push(dst_exe.to_string_lossy().to_string());
        }
    }

    Ok(json!({
        "dry_run": false,
        "action": "uninstall",
        "bin_dir": bin_dir.to_string_lossy(),
        "removed": removed,
        "exe_in_use": exe_locked,
        "path_updated": path_updated,
    }))
}

/// `wloom self-install [--bin-dir DIR] [--state-dir DIR] [--no-path] [--no-compat-baw] [--dry-run] [--uninstall] [--json]`
pub fn run(args: &[String]) -> i32 {
    let mut bin_dir_opt: Option<PathBuf> = None;
    let mut state_dir_opt: Option<PathBuf> = None;
    let mut touch_path = true;
    let mut compat_baw = true;
    let mut dry_run = false;
    let mut uninstall = false;
    let mut as_json = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--bin-dir" if i + 1 < args.len() => {
                i += 1;
                bin_dir_opt = Some(PathBuf::from(&args[i]));
            }
            "--state-dir" if i + 1 < args.len() => {
                i += 1;
                state_dir_opt = Some(PathBuf::from(&args[i]));
            }
            "--no-path" => touch_path = false,
            "--no-compat-baw" => compat_baw = false,
            "--dry-run" => dry_run = true,
            "--uninstall" => uninstall = true,
            "--json" => as_json = true,
            other => eprintln!("[warn] self-install: unknown option {other}"),
        }
        i += 1;
    }

    let state = state_dir_opt
        .map(|p| std::path::absolute(&p).unwrap_or(p))
        .unwrap_or_else(default_state_dir);
    let bin_dir = bin_dir_opt.unwrap_or_else(|| state.join("bin"));
    let Ok(cur_exe) = std::env::current_exe() else {
        eprintln!("[ERR] Could not resolve current wloom executable path.");
        return 1;
    };

    let res = if uninstall {
        uninstall_from_dir(&cur_exe, &bin_dir, touch_path, dry_run)
    } else {
        install_to_dir(&cur_exe, &bin_dir, compat_baw, touch_path, dry_run)
    };

    match res {
        Ok(val) => {
            if as_json {
                println!("{}", serde_json::to_string_pretty(&val).unwrap_or_default());
            } else if uninstall {
                println!("[OK] WinLoom uninstalled shims from {}", bin_dir.display());
                if val["exe_in_use"].as_bool().unwrap_or(false) {
                    println!("[INFO] wloom.exe is currently running from {}; delete that file after closing this shell.", bin_dir.display());
                }
            } else if dry_run {
                println!("[DRY-RUN] Would install wloom.exe + shims into {} and register User PATH.", bin_dir.display());
            } else {
                println!("[OK] Installed wloom.exe + shims (zone, baw) to {}", bin_dir.display());
                if val["path_updated"].as_bool().unwrap_or(false) {
                    println!("[OK] Added {} to User PATH (open a new terminal to use `wloom` and `zone` anywhere).", bin_dir.display());
                }
            }
            0
        }
        Err(e) => {
            eprintln!("[ERR] self-install failed: {e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_string_add_and_remove_are_idempotent_and_case_insensitive() {
        let base = r"C:\Windows\System32;C:\Users\<user>\.winloom\bin\";
        let (added, ch1) = add_dir_to_path_string(base, r"c:/users/<user>/.winloom/bin");
        assert!(!ch1, "duplicate entry with different case/slash should not be re-added");
        assert_eq!(added, base);

        let (added2, ch2) = add_dir_to_path_string(r"C:\Windows\System32", r"C:\Users\<user>\.winloom\bin\");
        assert!(ch2);
        assert_eq!(added2, r"C:\Windows\System32;C:\Users\<user>\.winloom\bin");

        let (removed, ch3) = remove_dir_from_path_string(&added2, r"c:\users\<user>\.winloom\bin");
        assert!(ch3);
        assert_eq!(removed, r"C:\Windows\System32");
    }

    #[test]
    fn install_and_uninstall_shims_without_touching_registry() {
        let tmp = std::env::temp_dir().join(format!("wloom-selfinst-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let fake_exe = tmp.join("source.exe");
        fs::write(&fake_exe, b"MZ-fake").unwrap();
        let bin = tmp.join("bin");

        let res = install_to_dir(&fake_exe, &bin, true, false, false).unwrap();
        assert_eq!(res["dry_run"], json!(false));
        assert!(bin.join("wloom.exe").is_file());
        assert!(bin.join("zone.cmd").is_file());
        assert!(bin.join("baw.cmd").is_file());
        assert!(fs::read_to_string(bin.join("zone.cmd")).unwrap().contains("%~dp0wloom.exe"));

        let un = uninstall_from_dir(&fake_exe, &bin, false, false).unwrap();
        assert_eq!(un["exe_in_use"], json!(false));
        assert!(!bin.join("wloom.exe").exists());
        assert!(!bin.join("zone.cmd").exists());
        assert!(!bin.join("baw.cmd").exists());

        let _ = fs::remove_dir_all(&tmp);
    }
}
