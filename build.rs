fn main() {
    println!("cargo:rerun-if-changed=assets/zero-terminal.ico");

    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/zero-terminal.ico")
            .set("ProductName", "Zero Terminal")
            .compile()
            .expect("Embed the Zero Terminal icon");
    }
}
