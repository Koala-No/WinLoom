# Contributing to WinSprig

Thank you for helping make Windows a first-class home for AI Coding Agents!

## Golden Rules

1. **Zero Personal Data Leaks**: Never commit real usernames (`C:\Users\<real>`), RFC 1918 private LAN IPs, MAC addresses, API keys, tokens, personal emails, or proxy endpoints. Use placeholders such as `C:\Users\<USER>`, `YourName`, `192.0.2.10`, or `user@example.com`.
2. **PowerShell 5.1 & 7 Dual Compatibility**: All `.ps1` files must use UTF-8 with BOM and avoid PowerShell 7-only operators (`??`, ternary `?:`, `&&`, `||`) so stock Windows 10/11 machines can run them cleanly.
3. **Safe & Reversible by Default**: Every mutating module must support `-DryRun` / `--dry-run` and back up modified user config/registry values before writing. Never touch Windows Firewall, network adapters, proxies, VPNs, RDP, or GPU drivers.
4. **Rust core**: the helper CLI lives in `src/` (`baw.exe`: `doctor`, `zone`, `agent-sync`, `privacy-gate`). Keep it dependency-light, zero-Python, and add `#[cfg(test)]` tests next to new logic.
5. **Verify Before PR**:
   ```powershell
   cargo test
   cargo build --release
   .\target\release\baw.exe privacy-gate --repo .
   ```

## Maintainers & Credits

WinSprig is maintained by Koala-No. The original project was created by **Hanqing (汉卿)** & **Gemini**, with contributions from **DeepSeek (肥鱼)**.
