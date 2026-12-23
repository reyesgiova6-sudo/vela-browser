fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "Vela");
        res.set("FileDescription", "Vela - navegador minimalista y privado");
        res.set("CompanyName", "Vela");
        res.set("LegalCopyright", "MIT (c) 2026 reyesgiova6-sudo");
        if let Err(err) = res.compile() {
            println!("cargo:warning=No se pudieron incrustar los recursos de Windows: {err}");
        }
    }
}
