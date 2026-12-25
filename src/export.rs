use crate::{
    tools::{find_developer_tool, TOOL_SPECS},
    util::*,
};
use std::{fs, io, path::PathBuf};
const LINUX: &[(&str, &str)] = &[
    ("coreutils", "Microsoft.Coreutils"),
    ("just", "casey.just"),
    ("tldr", "dbrgn.tealdeer"),
    ("eza", "eza-community.eza"),
    ("zoxide", "ajeetdsouza.zoxide"),
    ("starship", "Starship.Starship"),
    ("delta", "dandavison.delta"),
    ("difft", "Wilfred.difftastic"),
    ("yazi", "sxyazi.yazi"),
    ("lazygit", "JesseDuffield.lazygit"),
    ("btm", "Clement.bottom"),
    ("hx", "Helix.Helix"),
];
fn yaml(ids: &[&str]) -> String {
    let mut text = String::from("properties:\n  configurationVersion: '0.2.0'\n  resources:");
    if ids.is_empty() {
        text.push_str(" []");
    }
    text.push('\n');
    for id in ids {
        text.push_str(&format!("    - resource: Microsoft.WinGet.DSC/WinGetPackage\n      settings:\n        id: '{id}'\n        source: winget\n"));
    }
    text
}
fn export(args: &[String]) -> io::Result<()> {
    let mut state = default_state_dir();
    let mut dest = None;
    let mut linux = false;
    let mut json = false;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--json" => json = true,
            "--include-linux-cli" => linux = true,
            "--state-dir" | "--dsc" => {
                let path = PathBuf::from(
                    it.next()
                        .filter(|v| !v.is_empty() && !v.starts_with("--"))
                        .ok_or_else(|| io::Error::other("Missing path"))?,
                );
                if arg == "--dsc" {
                    dest = Some(path)
                } else {
                    state = path
                }
            }
            _ => return Err(io::Error::other(format!("Unknown option {arg}"))),
        }
    }
    let home = home_dir();
    // JVMS is portable and has no WinGet identity.
    let mut ids: Vec<_> = TOOL_SPECS
        .iter()
        .filter(|s| s.name != "jvms" && find_developer_tool(s.name, &home).is_some())
        .map(|s| s.package_id)
        .collect();
    if linux {
        for &(name, id) in LINUX {
            if which(name).is_some() {
                ids.push(id)
            }
        }
    }
    let text = yaml(&ids);
    if dest.is_some() || !json {
        let path = dest.unwrap_or_else(|| state.join("winloom.dsc.yaml"));
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, &text)?;
        if !json {
            println!("Saved {} packages to {}", ids.len(), path.display());
        }
    }
    if json {
        println!("{}", serde_json::json!({"packages":ids,"dsc":text}));
    }
    Ok(())
}
pub fn run(args: &[String]) -> i32 {
    match export(args) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("Export: {e}");
            1
        }
    }
}
#[test]
fn portable_manifest() {
    assert!(yaml(&[]).contains("resources: []"));
    let s = yaml(&["jdx.mise"]);
    assert!(s.contains("id: 'jdx.mise'"));
    assert!(!s.contains(char::from(92)));
}
