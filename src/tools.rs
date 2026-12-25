//! Native Rust developer toolchain inspector & local rule drafter (`wloom tools`).
//! Unifies the Developer profile (`uv, nvm, fnm, jvms, msys2, task` + core CLIs) inside `wloom`.
use crate::util::*;
use serde_json::{json, Value};
use std::env;
use std::path::{Path, PathBuf};

pub struct ToolSpec {
    pub name: &'static str,
    pub package_id: &'static str,
    pub conflicts: &'static [&'static str],
    pub env_hints: &'static [&'static str],
}

pub const TOOL_SPECS: [ToolSpec; 17] = [
    ToolSpec { name: "uv", package_id: "astral-sh.uv", conflicts: &[], env_hints: &[] },
    ToolSpec { name: "nvm", package_id: "AuthorSoftware.NVMWindows", conflicts: &["node", "fnm", "volta", "nvs"], env_hints: &["NVM_HOME", "NVM_SYMLINK"] },
    ToolSpec { name: "fnm", package_id: "Schniz.fnm", conflicts: &["nvm", "volta", "nvs"], env_hints: &["FNM_DIR"] },
    ToolSpec { name: "jvms", package_id: "ystyle/jvms v2.1.20 (portable)", conflicts: &["java", "javac"], env_hints: &["JAVA_HOME"] },
    ToolSpec { name: "msys2", package_id: "MSYS2.MSYS2", conflicts: &["gcc", "clang", "cl"], env_hints: &[] },
    ToolSpec { name: "task", package_id: "Task.Task", conflicts: &[], env_hints: &[] },
    ToolSpec { name: "mise", package_id: "jdx.mise", conflicts: &["nvm", "fnm", "jvms"], env_hints: &["MISE_DATA_DIR"] },
    ToolSpec { name: "chezmoi", package_id: "twpayne.chezmoi", conflicts: &[], env_hints: &[] },
    ToolSpec { name: "git", package_id: "Git.Git", conflicts: &[], env_hints: &[] },
    ToolSpec { name: "rg", package_id: "BurntSushi.ripgrep.MSVC", conflicts: &[], env_hints: &[] },
    ToolSpec { name: "fd", package_id: "sharkdp.fd", conflicts: &[], env_hints: &[] },
    ToolSpec { name: "jq", package_id: "jqlang.jq", conflicts: &[], env_hints: &[] },
    ToolSpec { name: "fzf", package_id: "junegunn.fzf", conflicts: &[], env_hints: &[] },
    ToolSpec { name: "bat", package_id: "sharkdp.bat", conflicts: &[], env_hints: &[] },
    ToolSpec { name: "7z", package_id: "7zip.7zip", conflicts: &[], env_hints: &[] },
    ToolSpec { name: "gh", package_id: "GitHub.cli", conflicts: &[], env_hints: &[] },
    ToolSpec { name: "pwsh", package_id: "Microsoft.PowerShell", conflicts: &[], env_hints: &[] },
];

pub const DEFAULT_DEV_TOOLS: [&str; 5] = ["uv", "nvm", "jvms", "msys2", "task"];

pub fn find_developer_tool(name: &str, home: &Path) -> Option<PathBuf> {
    if name == "msys2" {
        if let Some(sh) = which("msys2_shell.cmd") {
            return Some(sh);
        }
        let mut roots: Vec<PathBuf> = Vec::new();
        if let Some(path_os) = env::var_os("PATH") {
            for dir in env::split_paths(&path_os) {
                let s = dir.to_string_lossy().replace('/', "\\");
                let trimmed = s.trim_end_matches('\\');
                if let Some((parent, leaf)) = trimmed.rsplit_once('\\') {
                    if leaf.eq_ignore_ascii_case("bin") {
                        if let Some((msys_root, env_name)) = parent.rsplit_once('\\') {
                            let low = env_name.to_lowercase();
                            if matches!(low.as_str(), "ucrt64" | "mingw64" | "mingw32" | "clang64" | "clangarm64" | "usr") {
                                roots.push(PathBuf::from(msys_root));
                            }
                        }
                    }
                }
            }
        }
        if let Some(r) = env::var_os("MSYS2_ROOT") {
            roots.push(PathBuf::from(r));
        }
        let sys_drive = env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        roots.push(PathBuf::from(format!("{sys_drive}\\msys64")));
        for root in roots {
            let shell = root.join("msys2_shell.cmd");
            if shell.is_file() {
                return Some(shell);
            }
        }
        return None;
    }

    let mut fallbacks: Vec<PathBuf> = Vec::new();
    match name {
        "uv" => fallbacks.push(home.join(".local").join("bin").join("uv.exe")),
        "nvm" => {
            if let Some(nh) = env::var_os("NVM_HOME") {
                fallbacks.push(PathBuf::from(nh).join("nvm.exe"));
            }
            if let Some(la) = env::var_os("LOCALAPPDATA") {
                fallbacks.push(PathBuf::from(la).join("Author Software").join("nvm").join("nvm.exe"));
            }
            if let Some(ap) = env::var_os("APPDATA") {
                fallbacks.push(PathBuf::from(ap).join("nvm").join("nvm.exe"));
            }
        }
        "fnm" => {
            if let Some(la) = env::var_os("LOCALAPPDATA") {
                fallbacks.push(PathBuf::from(la).join("fnm").join("fnm.exe"));
            }
            fallbacks.push(home.join(".cargo").join("bin").join("fnm.exe"));
        }
        "jvms" => {
            fallbacks.push(home.join(PRIMARY_STATE_DIR).join("tools").join("jvms").join("jvms.exe"));
            fallbacks.push(home.join(LEGACY_STATE_DIR).join("tools").join("jvms").join("jvms.exe"));
        }
        _ => {}
    }
    which_with_fallbacks(name, &fallbacks)
}

pub fn inspect_tools(selected: &[String], home: &Path) -> Result<Vec<Value>, String> {
    let mut results = Vec::new();
    for raw in selected {
        let name = raw.trim().to_lowercase();
        let Some(spec) = TOOL_SPECS.iter().find(|s| s.name == name) else {
            let valid: Vec<&str> = TOOL_SPECS.iter().map(|s| s.name).collect();
            return Err(format!("Unknown tool '{name}'. Choose from: {}", valid.join(", ")));
        };
        if let Some(found) = find_developer_tool(spec.name, home) {
            results.push(json!({
                "name": spec.name,
                "status": "reuse",
                "path": found.to_string_lossy(),
                "package_id": spec.package_id,
                "conflicts": [],
            }));
            continue;
        }
        let mut conflicts: Vec<String> = Vec::new();
        for other in spec.conflicts {
            if find_developer_tool(other, home).is_some() {
                conflicts.push((*other).to_string());
            }
        }
        for hint in spec.env_hints {
            if env::var_os(hint).is_some_and(|v| !v.is_empty()) {
                conflicts.push((*hint).to_string());
            }
        }
        if !conflicts.is_empty() {
            results.push(json!({
                "name": spec.name,
                "status": "review",
                "path": Value::Null,
                "package_id": spec.package_id,
                "conflicts": conflicts,
            }));
        } else {
            results.push(json!({
                "name": spec.name,
                "status": "missing",
                "path": Value::Null,
                "package_id": spec.package_id,
                "conflicts": [],
            }));
        }
    }
    Ok(results)
}

pub fn render_rules_draft(selected: &[String], root_map_opt: Option<&Path>, state_dir: &Path, home: &Path) -> Result<String, String> {
    let mut root_map: Option<PathBuf> = match root_map_opt {
        Some(explicit) => {
            if !explicit.is_file() {
                return Err(format!("Map not found: {}", explicit.display()));
            }
            Some(std::path::absolute(explicit).unwrap_or_else(|_| explicit.to_path_buf()))
        }
        None => None,
    };
    if root_map.is_none() {
        if let Some(text) = read_text_lossy(&state_dir.join("config.json")) {
            if let Ok(v) = serde_json::from_str::<Value>(&text) {
                if let Some(rm) = v.get("root_map").and_then(|x| x.as_str()) {
                    let p = PathBuf::from(rm);
                    if p.is_file() {
                        root_map = Some(p);
                    }
                }
            }
        }
    }

    let mut lines = vec![
        "## Local developer tools".to_string(),
        "- Respect project tool versions, virtual environments and lockfiles first.".to_string(),
    ];
    if let Some(rm) = root_map {
        lines.push(format!("- Local resource map: `{}`.", rm.display()));
    }
    for name in selected {
        if let Some(p) = find_developer_tool(name, home) {
            lines.push(format!("- {name}: `{}`", p.display()));
        }
    }
    if which("esfind.ps1").is_some() {
        lines.push("- Search filenames with `esfind.ps1 \"keyword\" 20`.".to_string());
    } else if which("es").is_some() {
        lines.push("- If Everything is running, search filenames with `es -n 20 \"keyword\"`.".to_string());
    }
    if which("fd").is_some() {
        lines.push("- Use `fd` to check filenames in the project.".to_string());
    }
    if which("rg").is_some() {
        lines.push("- Search file contents with `rg`.".to_string());
    }
    if which("rulesync").is_some() || home.join(".config").join("rulesync").join(".rulesync").join("rules").exists() {
        lines.push("- Check the Rulesync source rules before editing generated files.".to_string());
    }
    Ok(lines.join("\n"))
}

/// `wloom tools [--tools uv,nvm,...] [--all] [--json] [--print-rules] [--root-map PATH] [--state-dir DIR]`
pub fn run(args: &[String]) -> i32 {
    let mut tools_raw: Vec<String> = Vec::new();
    let mut all = false;
    let mut as_json = false;
    let mut print_rules = false;
    let mut root_map_opt: Option<PathBuf> = None;
    let mut state_dir_opt: Option<PathBuf> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--tools" if i + 1 < args.len() => {
                i += 1;
                tools_raw.push(args[i].clone());
            }
            "--all" => all = true,
            "--json" => as_json = true,
            "--print-rules" => print_rules = true,
            "--root-map" if i + 1 < args.len() => {
                i += 1;
                root_map_opt = Some(PathBuf::from(&args[i]));
            }
            "--state-dir" if i + 1 < args.len() => {
                i += 1;
                state_dir_opt = Some(PathBuf::from(&args[i]));
            }
            other => {
                eprintln!("[ERR] tools: unknown argument {other}");
                return 2;
            }
        }
        i += 1;
    }

    if root_map_opt.is_some() && !print_rules {
        eprintln!("[ERR] --root-map requires --print-rules.");
        return 2;
    }

    let selected: Vec<String> = if all {
        TOOL_SPECS.iter().map(|s| s.name.to_string()).collect()
    } else if !tools_raw.is_empty() {
        let mut out = Vec::new();
        for item in &tools_raw {
            for part in item.split(',') {
                let t = part.trim().to_lowercase();
                if t.is_empty() {
                    eprintln!("[ERR] Empty tool name in --tools.");
                    return 2;
                }
                if !out.contains(&t) {
                    out.push(t);
                }
            }
        }
        out
    } else {
        DEFAULT_DEV_TOOLS.iter().map(|s| s.to_string()).collect()
    };

    let home = home_dir();
    let state = state_dir_opt
        .map(|p| std::path::absolute(&p).unwrap_or(p))
        .unwrap_or_else(default_state_dir);

    if print_rules {
        match render_rules_draft(&selected, root_map_opt.as_deref(), &state, &home) {
            Ok(draft) => {
                println!("{draft}");
                return 0;
            }
            Err(e) => {
                eprintln!("[ERR] {e}");
                return 1;
            }
        }
    }

    let items = match inspect_tools(&selected, &home) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("[ERR] {e}");
            return 2;
        }
    };

    if as_json {
        println!("{}", serde_json::to_string_pretty(&Value::Array(items)).unwrap_or_default());
        return 0;
    }

    let mut missing = Vec::new();
    let mut review = Vec::new();
    for item in &items {
        let name = item["name"].as_str().unwrap_or("");
        match item["status"].as_str().unwrap_or("") {
            "reuse" => println!("[reuse] {name} -> {}", item["path"].as_str().unwrap_or("")),
            "review" => {
                review.push(name.to_string());
                let c: Vec<&str> = item["conflicts"].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).collect()).unwrap_or_default();
                println!("[review] {name} -> found {}", c.join(", "));
            }
            _ => {
                missing.push(name.to_string());
                println!("[missing] {name} -> {}", item["package_id"].as_str().unwrap_or(""));
            }
        }
    }
    if !review.is_empty() {
        println!("[check] Check existing tools first. Retry without: {}", review.join(", "));
    } else if !missing.is_empty() {
        println!("To install the missing tools: .\\bootstrap.ps1 -Mode Developer -Tools {} -Install", missing.join(","));
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_tools_are_explicit() {
        assert!(!DEFAULT_DEV_TOOLS.contains(&"mise"));
        let mise = TOOL_SPECS.iter().find(|s| s.name == "mise").unwrap();
        assert_eq!(mise.conflicts, ["nvm", "fnm", "jvms"]);
        assert_eq!(mise.env_hints, ["MISE_DATA_DIR"]);
    }

    #[test]
    fn inspect_tools_rejects_unknown_tool() {
        let home = std::env::temp_dir();
        assert!(inspect_tools(&["not_a_real_tool".to_string()], &home).is_err());
    }
}
