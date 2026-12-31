fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=assets/app.ico");

    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        // Embed UAC requireAdministrator manifest in release builds so double-clicking
        // SoloDPI.exe automatically elevates while `cargo test` can run unelevated.
        if std::env::var("PROFILE").as_deref() == Ok("release") {
            res.set_manifest_file("app.manifest");
        }
        if std::path::Path::new("assets/app.ico").exists() {
            res.set_icon("assets/app.ico");
        }
        res.set("ProductName", "SoloDPI");
        res.set("FileDescription", "Uygulama Bazli DPI Yonlendirici");
        if let Err(e) = res.compile() {
            println!("cargo:warning=winres compile warning: {e}");
        }
    }
}
