//! WinLoom (经纬) CLI (`wloom`) — single zero-dependency native Rust binary.
//!
//! Subcommands:
//!   wloom doctor       [--json] [--save-before] [--save-after] [--report PATH] [--state-dir DIR]
//!   wloom tools        [--tools LIST] [--all] [--json] [--print-rules] [--root-map PATH] [--state-dir DIR]
//!   wloom zone         [--manifest PATH] [--state-dir DIR] <init|adopt|tree|find|cards|audit> [...]
//!   wloom agent-sync   [--state-dir DIR] <sync|rollback> [--into-rulesync] [...]
//!   wloom self-install [--bin-dir DIR] [--state-dir DIR] [--no-path] [--dry-run] [--uninstall]
//!   wloom privacy-gate [--repo PATH] [--local-denylist PATH] [--skip-git] [--install-hook]
mod agent_sync;
mod doctor;
mod export;
mod xdg;
mod privacy_gate;
mod self_install;
mod tools;
mod util;
mod zone;

use std::io::{self, IsTerminal};
use std::process::ExitCode;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn help() {
    println!("wloom {VERSION} — WinLoom (经纬) CLI");
    println!("Weave Windows 10/11 into a zero-friction, Agent-native workstation.");
    println!();
    println!("USAGE:");
    println!("  wloom doctor       [--json] [--save-before] [--save-after] [--report PATH] [--state-dir DIR]");
    println!("  wloom xdg [--state-dir DIR] [--config-home DIR] [--data-home DIR] [--cache-home DIR] [--dry-run] [--restore] [--no-registry] [--json]");
    println!("  wloom export [--dsc PATH] [--json] [--include-linux-cli] [--state-dir DIR]");
    println!("  wloom tools        [--tools uv,nvm,...] [--all] [--json] [--print-rules] [--root-map PATH]");
    println!("  wloom zone         [--manifest PATH] [--state-dir DIR] <init|adopt|tree|find|cards|audit> [options]");
    println!("  wloom agent-sync   [--state-dir DIR] <sync|rollback> [--into-rulesync] [options]");
    println!("  wloom self-install [--bin-dir DIR] [--dry-run] [--uninstall]");
    println!("  wloom privacy-gate [--repo PATH] [--local-denylist PATH] [--skip-git] [--install-hook]");
    println!();
    println!("  wloom --version | --help");
}

/// Detect whether `wloom.exe` was double-clicked directly from Explorer (sole process in console)
/// so the diagnostic window stays readable instead of flashing and closing immediately.
fn is_standalone_explorer_console() -> bool {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
        }
        if !io::stdout().is_terminal() || !io::stdin().is_terminal() {
            return false;
        }
        let mut pids = [0u32; 4];
        let attached = unsafe { GetConsoleProcessList(pids.as_mut_ptr(), 4) };
        return attached == 1;
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else {
        let code = doctor::run(&[]);
        println!("\nTip: Run `wloom --help` for all commands, or `wloom self-install` to add `wloom` to PATH.");
        if is_standalone_explorer_console() {
            println!("Press Enter to close...");
            let mut buf = String::new();
            let _ = io::stdin().read_line(&mut buf);
        }
        return ExitCode::from((code & 0xff) as u8);
    };
    let rest = &args[1..];
    let code = match cmd.as_str() {
        "doctor" => doctor::run(rest),
        "xdg" => xdg::run(rest),
        "export" => export::run(rest),
        "tools" => tools::run(rest),
        "zone" => zone::run(rest),
        "agent-sync" => agent_sync::run(rest),
        "self-install" => self_install::run(rest),
        "privacy-gate" => privacy_gate::run(rest),
        "--version" | "-V" | "version" => {
            println!("wloom {VERSION}");
            0
        }
        "--help" | "-h" | "help" => {
            help();
            0
        }
        other => {
            eprintln!("[ERR] unknown subcommand: {other}");
            help();
            2
        }
    };
    ExitCode::from((code & 0xff) as u8)
}
