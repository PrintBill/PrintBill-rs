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
    res.set("FileVersion", "1.2.0.0");
    res.set("ProductVersion", "1.2.0");
    res.set("OriginalFilename", "PrintBill.exe");
    let _ = res.compile();
}
