fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        println!("cargo:rerun-if-changed=assets/winsprig.ico");
        winresource::WindowsResource::new()
            .set_icon("assets/winsprig.ico")
            .set("ProductName", "WinSprig")
            .set("FileDescription", "WinSprig Windows CLI")
            .set("OriginalFilename", "baw.exe")
            .compile()
            .expect("failed to embed WinSprig Windows resources");
    }
}
