//! Shared helpers: PATH lookup, registry reads, home dir, small fs helpers.
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn home_dir() -> PathBuf {
    env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\"))
}

pub fn default_state_dir() -> PathBuf {
    home_dir().join(".better-ai-windows")
}

/// `shutil.which` equivalent: search PATH with PATHEXT extensions.
pub fn which(cmd: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    let exts: Vec<String> = env::var("PATHEXT")
        .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into())
        .split(';')
        .filter(|s| !s.is_empty())
        .map(|s| s.to_lowercase())
        .collect();
    let has_ext = Path::new(cmd).extension().is_some();
    for dir in env::split_paths(&path) {
        let base = dir.join(cmd);
        if has_ext {
            if base.is_file() {
                return Some(base);
            }
        } else {
            for e in &exts {
                let cand = dir.join(format!("{}{}", cmd, e));
                if cand.is_file() {
                    return Some(cand);
                }
            }
            if base.is_file() {
                return Some(base);
            }
        }
    }
    None
}

/// Run `reg query <key> /v <name>` and return the raw value data string.
pub fn reg_value(key: &str, name: &str) -> Option<String> {
    let out = Command::new("reg").args(["query", key, "/v", name]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with(name) {
            // NAME    TYPE    DATA
            let parts: Vec<&str> = t.split_whitespace().collect();
            if parts.len() >= 3 {
                return Some(parts[2..].join(" "));
            }
        }
    }
    None
}

/// Parse a REG_DWORD data string ("0x1" / "1") into i64.
pub fn parse_reg_dword(v: Option<String>) -> i64 {
    match v {
        Some(s) => {
            let s = s.trim();
            if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
                i64::from_str_radix(hex, 16).unwrap_or(0)
            } else {
                s.parse::<i64>().unwrap_or(0)
            }
        }
        None => 0,
    }
}

/// `reg query <key> /s` and collect all data of values named `value_name`.
pub fn reg_find_values(key: &str, value_name: &str) -> Vec<String> {
    let mut res = Vec::new();
    let Ok(out) = Command::new("reg").args(["query", key, "/s"]).output() else { return res };
    if !out.status.success() {
        return res;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix(value_name) {
            let rest = rest.trim_start();
            if rest.to_uppercase().starts_with("REG_") {
                let mut it = rest.splitn(2, char::is_whitespace);
                let _ty = it.next();
                let data = it.next().unwrap_or("").trim();
                if !data.is_empty() {
                    res.push(data.to_string());
                }
            }
        }
    }
    res
}

pub fn read_text_lossy(path: &Path) -> Option<String> {
    let raw = std::fs::read(path).ok()?;
    let s = String::from_utf8_lossy(&raw).to_string();
    Some(s.trim_start_matches('\u{feff}').to_string())
}

