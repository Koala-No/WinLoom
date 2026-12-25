//! Shared helpers: PATH lookup, registry reads, home/state dir resolution, small fs helpers.
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const PRIMARY_STATE_DIR: &str = ".winloom";
pub const LEGACY_STATE_DIR: &str = ".better-ai-windows";

pub fn home_dir() -> PathBuf {
    env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\"))
}

/// Prefer `~/.winloom`; transparently reuse legacy `~/.better-ai-windows` when it already exists
/// and `~/.winloom` has not been created yet, so existing backups/configs continue working seamlessly.
pub fn resolve_state_dir_for_home(home: &Path) -> PathBuf {
    let primary = home.join(PRIMARY_STATE_DIR);
    if primary.exists() {
        return primary;
    }
    let legacy = home.join(LEGACY_STATE_DIR);
    if legacy.exists() {
        return legacy;
    }
    primary
}

pub fn default_state_dir() -> PathBuf {
    resolve_state_dir_for_home(&home_dir())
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

/// Search PATH first, then check explicit fallback file locations.
pub fn which_with_fallbacks(cmd: &str, fallbacks: &[PathBuf]) -> Option<PathBuf> {
    if let Some(p) = which(cmd) {
        return Some(p);
    }
    for cand in fallbacks {
        if cand.is_file() {
            return Some(cand.clone());
        }
    }
    None
}

/// Run `reg query <key> /v <name>` and return `(reg_type, raw_value_data)`.
pub fn reg_value_typed(key: &str, name: &str) -> Option<(String, String)> {
    let out = Command::new("reg").args(["query", key, "/v", name]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix(name) {
            let rest = rest.trim_start();
            if rest.to_uppercase().starts_with("REG_") {
                let mut it = rest.splitn(2, char::is_whitespace);
                let ty = it.next().unwrap_or("REG_SZ").trim().to_string();
                let data = it.next().unwrap_or("").trim().to_string();
                return Some((ty, data));
            }
        }
    }
    None
}

/// Run `reg query <key> /v <name>` and return the raw value data string.
pub fn reg_value(key: &str, name: &str) -> Option<String> {
    reg_value_typed(key, name).map(|(_, data)| data)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_dir_prefers_winloom_and_falls_back_to_legacy() {
        let base = env::temp_dir().join(format!("wloom-util-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();

        // Fresh home -> .winloom
        assert_eq!(resolve_state_dir_for_home(&base), base.join(".winloom"));

        // Existing legacy home -> .better-ai-windows
        std::fs::create_dir_all(base.join(".better-ai-windows")).unwrap();
        assert_eq!(resolve_state_dir_for_home(&base), base.join(".better-ai-windows"));

        // Both exist -> .winloom wins
        std::fs::create_dir_all(base.join(".winloom")).unwrap();
        assert_eq!(resolve_state_dir_for_home(&base), base.join(".winloom"));

        let _ = std::fs::remove_dir_all(&base);
    }
}
