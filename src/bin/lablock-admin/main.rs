//! lablock-admin.exe
//!
//! - tanpa argumen : aplikasi admin (meminta hak administrator lewat UAC)
//! - `--identity`  : layar "Masukkan NIM dan Nama" saat mahasiswa login (dibuka oleh agen)
//! - `--unlock`    : jendela buka-kunci sementara untuk dosen (Ctrl+Alt+Shift+L)
//! - `--uninstall` : uninstall satu klik (dipanggil dari Settings > Apps)
#![windows_subsystem = "windows"]

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
mod admin_app;
#[cfg(windows)]
mod student;
#[cfg(windows)]
mod theme;
#[cfg(windows)]
mod uninstall_win;

#[cfg(windows)]
fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--identity") => student::identity_main(),
        Some("--unlock") => student::unlock_main(),
        Some("--uninstall") => uninstall_win::main(),
        _ => admin_app::main(),
    }
}
