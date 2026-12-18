//! Jendela uninstall satu klik (dibuka dari Settings > Apps atau dari LabLock Admin).
use crate::theme::{self, *};
use eframe::egui::{self, Color32, RichText};
use lablock::{admin, util};

pub fn main() {
    if !util::is_elevated() && crate::admin_app::relaunch_as_admin("--uninstall") {
        return;
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Uninstall LabLock")
            .with_inner_size([520.0, 470.0])
            .with_resizable(false)
            .with_icon(theme::window_icon()),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "Uninstall LabLock",
        options,
        Box::new(|cc| {
            theme::setup(&cc.egui_ctx);
            Ok(Box::new(UninstallApp {
                logo: theme::load_logo(&cc.egui_ctx),
                backup: true,
                result: None,
            }))
        }),
    );
}

struct UninstallApp {
    logo: egui::TextureHandle,
    backup: bool,
    result: Option<(bool, Vec<String>)>,
}

impl eframe::App for UninstallApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("head")
            .frame(egui::Frame::none().fill(NAVY).inner_margin(egui::Margin::symmetric(16.0, 12.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    theme::logo(ui, &self.logo, 44.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Uninstall LabLock").size(18.0).strong().color(Color32::WHITE));
                        ui.label(RichText::new("Pengunci Komputer Laboratorium").size(13.0).color(CYAN));
                    });
                });
            });
        egui::CentralPanel::default().frame(egui::Frame::none().fill(BG).inner_margin(16.0)).show(ctx, |ui| {
            card(ui, "", "", |ui| match &self.result {
                None => {
                    if !util::is_elevated() {
                        theme::notice(ui, "Butuh hak administrator. Tutup lalu buka lagi dan pilih Yes di jendela UAC.", RED, RED_BG);
                        return;
                    }
                    ui.label(RichText::new("Hapus LabLock dari komputer ini?").size(18.0).strong().color(NAVY));
                    ui.add_space(4.0);
                    ui.label(RichText::new("Semua dilakukan otomatis:").color(MUTED));
                    for t in [
                        "Penguncian dimatikan dan service dihapus",
                        "Pembatasan dicabut dari semua akun mahasiswa",
                        "Pengaturan dan folder program dihapus",
                    ] {
                        ui.label(format!("   ✔  {t}"));
                    }
                    ui.label(RichText::new("   Folder proyek mahasiswa tidak dihapus.").color(MUTED));
                    ui.add_space(8.0);
                    ui.checkbox(&mut self.backup, "Simpan salinan log aktivitas ke Desktop");
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.add(primary("🗑  Uninstall", RED).min_size(egui::vec2(160.0, 42.0))).clicked() {
                            self.result = Some(admin::uninstall(self.backup));
                        }
                        if ui.add(egui::Button::new("Batal").min_size(egui::vec2(90.0, 42.0))).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                }
                Some((ok, log)) => {
                    if *ok {
                        ui.label(RichText::new("✔  LabLock sudah dihapus").size(18.0).strong().color(GREEN));
                    } else {
                        ui.label(RichText::new("✖  Uninstall gagal").size(18.0).strong().color(RED));
                    }
                    ui.add_space(4.0);
                    for l in log {
                        ui.label(RichText::new(l).color(if l.contains("GAGAL") { RED } else { TEXT }));
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if *ok && ui.add(primary("↻  Restart sekarang", NAVY).min_size(egui::vec2(170.0, 42.0))).clicked() {
                            let _ = std::process::Command::new("shutdown").args(["/r", "/t", "5"]).spawn();
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if ui.add(egui::Button::new("Tutup").min_size(egui::vec2(90.0, 42.0))).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                }
            });
        });
    }
}
