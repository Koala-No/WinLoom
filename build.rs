fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        println!("cargo:rerun-if-changed=assets/winloom.ico");
        winresource::WindowsResource::new()
            .set_icon("assets/winloom.ico")
            .set("ProductName", "WinLoom")
            .set("FileDescription", "WinLoom (经纬) — Agent-Native Windows Workstation CLI")
            .set("OriginalFilename", "wloom.exe")
            .compile()
            .expect("failed to embed WinLoom Windows resources");
    }
}
