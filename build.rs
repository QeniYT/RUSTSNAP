fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/rustsnap.ico");
        println!("cargo:rerun-if-changed=assets/rustsnap_paused.ico");
        let display_version = env!("CARGO_PKG_VERSION");
        winresource::WindowsResource::new()
            .set("FileVersion", &display_version)
            .set("ProductVersion", &display_version)
            .set_icon("assets/rustsnap.ico")
            .set_icon_with_id("assets/rustsnap_paused.ico", "2")
            .compile()
            .expect("failed to embed the RustSnap application icon");
    }
}
