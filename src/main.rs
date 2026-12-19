//! Better AI Windows CLI (`baw`) — single zero-Python binary.
//!
//! Subcommands:
//!   baw doctor  [--json] [--save-before] [--save-after] [--report PATH] [--state-dir DIR]
//!   baw zone    [--manifest PATH] [--state-dir DIR] <init|tree|find|cards|audit> [...]
//!   baw agent-sync [--state-dir DIR] <sync|rollback> [...]
//!   baw privacy-gate [--repo PATH] [--local-denylist PATH] [--skip-git]
mod agent_sync;
mod doctor;
mod privacy_gate;
mod util;
mod zone;

use std::process::ExitCode;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn help() {
    println!("baw {VERSION} — Better AI Windows CLI");
    println!();
    println!("USAGE:");
    println!("  baw doctor  [--json] [--save-before] [--save-after] [--report PATH] [--state-dir DIR]");
    println!("  baw zone    [--manifest PATH] [--state-dir DIR] <init|tree|find|cards|audit> [options]");
    println!("  baw agent-sync [--state-dir DIR] <sync|rollback> [options]");
    println!("  baw privacy-gate [--repo PATH] [--local-denylist PATH] [--skip-git]");
    println!();
    println!("  baw --version | --help");
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else {
        help();
        return ExitCode::from(2);
    };
    let rest = &args[1..];
    let code = match cmd.as_str() {
        "doctor" => doctor::run(rest),
        "zone" => zone::run(rest),
        "agent-sync" => agent_sync::run(rest),
        "privacy-gate" => privacy_gate::run(rest),
        "--version" | "-V" | "version" => {
            println!("baw {VERSION}");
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
