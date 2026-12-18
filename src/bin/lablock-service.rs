// Windows Service LabLock (dijalankan oleh Windows sebagai SYSTEM, bukan dibuka manual).
#![windows_subsystem = "windows"]

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    let _ = lablock::service::run_dispatcher();
}
