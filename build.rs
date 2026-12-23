fn main() {
    // Give the Windows program its icon and version details. A missing resource compiler is not fatal.
    println!("cargo:rerun-if-changed=assets/kerfly.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") && std::path::Path::new("assets/kerfly.ico").exists() {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/kerfly.ico").set("ProductName", "Kerfly").set("FileDescription", "Kerfly");
        if let Err(e) = r.compile() {
            println!("cargo:warning=No icon embedded: {e}");
        }
    }
}
