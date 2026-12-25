use crate::util::{default_state_dir, home_dir};
use serde_json::{json, Value};
use std::{fs, io, path::PathBuf};

pub const KEYS: [&str; 3] = ["XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME"];
fn defaults(home: PathBuf) -> [PathBuf; 3] {
    [
        home.join(".config"),
        home.join(".local").join("share"),
        home.join(".cache"),
    ]
}

#[cfg(windows)]
fn update(snapshot: &std::path::Path, paths: &[PathBuf; 3], restore: bool) -> io::Result<()> {
    use std::io::Write;
    use std::os::windows::fs::OpenOptionsExt;
    use winreg::{enums::*, RegKey, RegValue};
    if restore && !snapshot.try_exists()? {
        return Ok(());
    }
    fs::create_dir_all(snapshot.parent().unwrap())?;
    // Hold an exclusive Windows handle until writes and any rollback finish.
    let _lock = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(snapshot.with_extension("lock"))?;
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags("Environment", KEY_QUERY_VALUE | KEY_SET_VALUE)?;
    let mut old = json!({});
    for name in KEYS {
        old[name] = match key.get_raw_value(name) {
            Ok(raw) => {
                let kind = match raw.vtype {
                    REG_SZ => "REG_SZ",
                    REG_EXPAND_SZ => "REG_EXPAND_SZ",
                    _ => return Err(io::Error::other("Unexpected XDG registry type")),
                };
                json!({"existed":true,"value":key.get_value::<String,_>(name)?,"type":kind})
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => json!({"existed":false,"value":null}),
            Err(e) => return Err(e),
        };
    }
    if !restore && !snapshot.try_exists()? {
        let temp = snapshot.with_extension("tmp");
        let mut file = fs::File::create(&temp)?;
        file.write_all(&serde_json::to_vec_pretty(&old)?)?;
        file.sync_all()?;
        drop(file);
        fs::rename(temp, snapshot)?;
    }
    let baseline: Value = serde_json::from_slice(&fs::read(snapshot)?)?;
    for name in KEYS {
        let entry = &baseline[name];
        if !(entry["existed"] == false
            || (entry["existed"] == true
                && entry["value"].is_string()
                && matches!(entry["type"].as_str(), Some("REG_SZ" | "REG_EXPAND_SZ"))))
        {
            return Err(io::Error::other("Invalid XDG snapshot"));
        }
    }
    let apply = |name: &str, entry: &Value| -> io::Result<()> {
        if entry["existed"] == false {
            return match key.delete_value(name) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                result => result,
            };
        }
        let value = entry["value"].as_str().unwrap();
        let bytes = value
            .encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect();
        let vtype = if entry["type"] == "REG_EXPAND_SZ" {
            REG_EXPAND_SZ
        } else {
            REG_SZ
        };
        key.set_raw_value(name, &RegValue { bytes, vtype })
    };
    for (i, name) in KEYS.iter().enumerate() {
        let result = if restore {
            apply(name, &baseline[*name])
        } else {
            key.set_value(name, &paths[i].as_os_str())
        };
        if let Err(e) = result {
            for previous in &KEYS[..i] {
                apply(previous, &old[*previous])?;
            }
            return Err(e);
        }
    }
    crate::self_install::win_env::broadcast_environment_change();
    if restore {
        fs::remove_file(snapshot)?;
    }
    Ok(())
}
fn execute(args: &[String]) -> io::Result<Value> {
    let mut state = default_state_dir();
    let mut paths = defaults(home_dir());
    let (mut dry, mut restore, mut skip) = (false, false, false);
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let target = match arg.as_str() {
            "--dry-run" => {
                dry = true;
                continue;
            }
            "--restore" => {
                restore = true;
                continue;
            }
            "--no-registry" => {
                skip = true;
                continue;
            }
            "--json" => continue,
            "--state-dir" => &mut state,
            "--config-home" => &mut paths[0],
            "--data-home" => &mut paths[1],
            "--cache-home" => &mut paths[2],
            _ => return Err(io::Error::other(format!("Unknown option {arg}"))),
        };
        *target = it
            .next()
            .filter(|s| !s.is_empty() && !s.starts_with("--"))
            .ok_or_else(|| io::Error::other(format!("Missing value for {arg}")))?
            .into();
    }
    let snapshot = state.join("backups/xdg-snapshot.json");
    let mut output = json!({"restore":restore,"dry_run":dry,"no_registry":skip});
    if !restore {
        for (name, path) in KEYS.iter().zip(&paths) {
            if !path.is_absolute() {
                return Err(io::Error::other("XDG locations must be absolute"));
            }
            output[*name] = json!(path);
        }
        if !dry {
            for path in &paths {
                fs::create_dir_all(path)?;
            }
        }
    }
    if !dry && !skip {
        #[cfg(windows)]
        update(&snapshot, &paths, restore)?;
        #[cfg(not(windows))]
        return Err(io::Error::other("Registry requires Windows"));
    }
    Ok(output)
}
pub fn run(args: &[String]) -> i32 {
    match execute(args) {
        Ok(v) => {
            if args.iter().any(|a| a == "--json") {
                println!("{v:#}")
            } else {
                println!("XDG: {v}")
            };
            0
        }
        Err(e) => {
            eprintln!("XDG: {e}");
            1
        }
    }
}
#[test]
fn xdg_paths() {
    let home = PathBuf::from("home");
    assert_eq!(defaults(home.clone())[1], home.join(".local/share"));
    assert!(execute(&["--config-home".into(), "--dry-run".into()]).is_err());
}
