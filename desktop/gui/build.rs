//! The Windows exe's icon and details (the window's own icon is set in
//! main.rs, for every platform).

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "QuitLock");
        res.set("FileDescription", "QuitLock");
        res.set("LegalCopyright", "GPL-3.0-or-later");
        res.compile()
            .expect("the Windows resources (icon) did not compile");
    }
}
