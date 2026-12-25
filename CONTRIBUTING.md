# Contributing to WinLoom (经纬)

Thank you for helping make Windows a first-class home for AI Coding Agents!

## Golden Rules

1. **Zero Personal Data Leaks**: Never commit real usernames (`C:\Users\<real>`), RFC 1918 private LAN IPs, MAC addresses, API keys, tokens, personal emails, or proxy endpoints. Use placeholders such as `C:\Users\<user>`, `YourName`, `192.0.2.10`, or `user@example.com`. Run `wloom privacy-gate --install-hook` to guard commits automatically.
2. **PowerShell 5.1 & 7 Dual Compatibility**: All `.ps1` files must use UTF-8 with BOM and avoid PowerShell 7-only operators (`??`, ternary `?:`, `&&`, `||`) so stock Windows 10/11 machines can run them cleanly.
3. **Safe & Reversible by Default**: Every mutating module must support `-DryRun` / `--dry-run`, preserve user customizations via non-destructive block stripping, and back up modified config/registry values before writing. Never touch Windows Firewall, network adapters, proxies, VPNs, RDP, or GPU drivers.
4. **Rust Core (`wloom.exe`)**: Keep `src/` dependency-light, zero-Python, backward-compatible with legacy `.better-ai-windows` state/markers, and add `#[cfg(test)]` tests next to new logic.
5. **Verify Before PR**:
   ```powershell
   cargo test
   cargo build --release
   .\target\release\wloom.exe privacy-gate --repo .
   ```

## Maintainers & Credits

WinLoom (经纬) is independently maintained by **Koala-No**. The original upstream project was created by **Hanqing (汉卿)** & **Gemini**, with contributions from **DeepSeek (肥鱼)**.
