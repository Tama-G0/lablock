//! lablock-admin.exe
//!
//! - tanpa argumen : aplikasi admin (meminta hak administrator lewat UAC)
//! - `--identity`  : layar "Masukkan NIM dan Nama" saat mahasiswa login (dibuka oleh agen)
//! - `--unlock`    : jendela buka-kunci sementara untuk dosen (Ctrl+Alt+Shift+L)
#![windows_subsystem = "windows"]

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
mod admin_app;
#[cfg(windows)]
mod student;

#[cfg(windows)]
fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--identity") => student::identity_main(),
        Some("--unlock") => student::unlock_main(),
        _ => admin_app::main(),
    }
}

/// Gaya tampilan bersama.
#[cfg(windows)]
pub fn setup_style(ctx: &eframe::egui::Context) {
    use eframe::egui;
    ctx.set_visuals(egui::Visuals::light());
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    for (ts, font) in style.text_styles.iter_mut() {
        font.size = match ts {
            egui::TextStyle::Heading => 22.0,
            egui::TextStyle::Small => 12.0,
            _ => 15.0,
        };
    }
    ctx.set_style(style);
}
