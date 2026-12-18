// Pasang ikon (logo) dan info versi ke file .exe Windows.
fn main() {
    println!("cargo:rerun-if-changed=assets/lablock.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    if std::env::var("HOST").map(|h| !h.contains("windows")).unwrap_or(false) {
        // Cross-compile dari Linux memakai windres milik MinGW.
        res.set_toolkit_path("/usr/bin");
        res.set_windres_path("x86_64-w64-mingw32-windres");
        res.set_ar_path("x86_64-w64-mingw32-ar");
    }
    res.set_icon("assets/lablock.ico");
    res.set("ProductName", "LabLock");
    res.set("FileDescription", "LabLock - Pengunci Komputer Laboratorium");
    res.set("CompanyName", "PSDKU Politeknik Negeri Pontianak di Kabupaten Sukamara");
    if let Err(e) = res.compile() {
        println!("cargo:warning=ikon .exe tidak terpasang: {e}");
    }
}
