fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() != "windows" {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/app.ico");
    res.set("FileDescription", "PrintBill");
    res.set("ProductName", "PrintBill");
    res.set("CompanyName", "PrintBill");
    res.set("LegalCopyright", "Copyright (c) 2026 PrintBill");
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let parts: Vec<&str> = version.split('.').collect();
    let quad = if parts.len() == 3 {
        format!("{}.{}.{}.0", parts[0], parts[1], parts[2])
    } else {
        version.clone()
    };
    res.set("FileVersion", &quad);
    res.set("ProductVersion", &version);
    res.set("OriginalFilename", "PrintBill.exe");
    let _ = res.compile();
}
