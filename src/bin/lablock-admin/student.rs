//! Jendela yang tampil di akun mahasiswa: identitas (NIM) dan buka-kunci sementara.
use eframe::egui::{self, Color32, RichText};
use lablock::config::Config;
use lablock::{activity_log, session, unlock};
use std::time::{Duration, Instant};

const BLUE: Color32 = Color32::from_rgb(23, 54, 93);
const RED: Color32 = Color32::from_rgb(185, 28, 28);
const GREEN: Color32 = Color32::from_rgb(22, 128, 61);
const GRAY: Color32 = Color32::from_rgb(100, 100, 100);

fn load_config() -> Config {
    Config::load().unwrap_or_default()
}

/// "HH:MM" waktu lokal `minutes` menit dari sekarang.
fn clock_after(minutes: u64) -> String {
    let now = activity_log::now_string(); // AAAA-BB-HH JJ:MM:DD
    let h: u64 = now[11..13].parse().unwrap_or(0);
    let m: u64 = now[14..16].parse().unwrap_or(0);
    let total = (h * 60 + m + minutes) % (24 * 60);
    format!("{:02}:{:02}", total / 60, total % 60)
}

// ---------------------------------------------------------------- identitas

pub fn identity_main() {
    if session::my_identity().is_some() {
        return;
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("LabLock - Identitas Mahasiswa")
            .with_fullscreen(true)
            .with_decorations(false)
            .with_always_on_top(),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "LabLock Identitas",
        options,
        Box::new(|cc| {
            crate::setup_style(&cc.egui_ctx);
            Ok(Box::new(IdentityApp::new()))
        }),
    );
}

struct IdentityApp {
    cfg: Config,
    nim: String,
    name: String,
    error: String,
    done: bool,
    computer: String,
}

impl IdentityApp {
    fn new() -> Self {
        IdentityApp {
            cfg: load_config(),
            nim: String::new(),
            name: String::new(),
            error: String::new(),
            done: false,
            computer: std::env::var("COMPUTERNAME").unwrap_or_default(),
        }
    }

    fn submit(&mut self, ctx: &egui::Context) {
        let nim = self.nim.trim().to_string();
        let name = self.name.trim().to_string();
        if !self.cfg.valid_nim(&nim) {
            self.error = format!(
                "NIM tidak valid. Minimal {} karakter, hanya huruf dan angka.",
                self.cfg.nim_min_length
            );
            return;
        }
        if name.chars().count() < 3 {
            self.error = "Isi nama lengkap Anda.".into();
            return;
        }
        match session::write_my_identity(&nim, &name) {
            Ok(_) => {
                self.done = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => self.error = format!("Gagal menyimpan: {e}"),
        }
    }
}

impl eframe::App for IdentityApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Tidak bisa ditutup (Alt+F4) sebelum mengisi identitas.
        if ctx.input(|i| i.viewport().close_requested()) && !self.done {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        // Tetap di depan.
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint_after(Duration::from_secs(1));

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BLUE))
            .show(ctx, |ui| {
                let avail = ui.available_size();
                ui.add_space((avail.y / 2.0 - 230.0).max(20.0));
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("🔒 Laboratorium Komputer").size(30.0).strong().color(Color32::WHITE));
                    ui.label(RichText::new(format!("Komputer {}", self.computer)).size(16.0).color(Color32::from_gray(200)));
                    ui.add_space(20.0);
                });
                ui.horizontal(|ui| {
                    ui.add_space(((avail.x - 476.0) / 2.0).max(0.0));
                    egui::Frame::none()
                        .fill(Color32::WHITE)
                        .rounding(10.0)
                        .inner_margin(28.0)
                        .show(ui, |ui| ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                            ui.set_width(420.0);
                            // Kolom isian terlihat jelas di atas kartu putih.
                            let v = ui.visuals_mut();
                            v.extreme_bg_color = Color32::from_gray(243);
                            v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, Color32::from_gray(170));
                            v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, Color32::from_gray(120));
                            ui.label(RichText::new("Masukkan identitas Anda").size(20.0).strong());
                            ui.label(RichText::new("Identitas dicatat selama Anda memakai komputer ini.").color(GRAY));
                            ui.add_space(12.0);
                            ui.label("NIM");
                            let r1 = ui.add(egui::TextEdit::singleline(&mut self.nim).desired_width(f32::INFINITY).hint_text("contoh: 2201234567"));
                            if self.nim.is_empty() && self.name.is_empty() && !r1.has_focus() {
                                r1.request_focus();
                            }
                            ui.label("Nama lengkap");
                            let r2 = ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(f32::INFINITY));
                            let enter = (r1.lost_focus() || r2.lost_focus()) && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            ui.add_space(10.0);
                            if !self.error.is_empty() {
                                ui.label(RichText::new(&self.error).color(RED));
                            }
                            let btn = egui::Button::new(RichText::new("Mulai").size(18.0).strong().color(Color32::WHITE))
                                .fill(Color32::from_rgb(37, 99, 235))
                                .min_size(egui::vec2(420.0, 42.0));
                            if ui.add(btn).clicked() || enter {
                                self.submit(ctx);
                            }
                        }));
                });
            });
    }
}

// ---------------------------------------------------------------- buka kunci

pub fn unlock_main() {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("LabLock - Buka Kunci Sementara")
            .with_inner_size([440.0, 330.0])
            .with_resizable(false)
            .with_always_on_top(),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "LabLock Buka Kunci",
        options,
        Box::new(|cc| {
            crate::setup_style(&cc.egui_ctx);
            Ok(Box::new(UnlockApp::new()))
        }),
    );
}

enum State {
    Input,
    Waiting(Instant),
    Success(Instant),
}

struct UnlockApp {
    cfg: Config,
    session: u32,
    password: String,
    minutes: u64,
    state: State,
    error: String,
}

impl UnlockApp {
    fn new() -> Self {
        UnlockApp {
            cfg: load_config(),
            session: session::current_session(),
            password: String::new(),
            minutes: 30,
            state: State::Input,
            error: String::new(),
        }
    }

    fn try_unlock(&mut self) {
        let key = unlock::derive_key(&self.cfg.unlock_salt, &self.password);
        let until = unlock::now_unix() + self.minutes * 60;
        let logon = session::logon_time(self.session);
        let tok = unlock::token(&key, self.session, logon, until);
        self.password.clear();
        match session::write_my_unlock(until, &tok) {
            Ok(_) => {
                self.error.clear();
                self.state = State::Waiting(Instant::now());
            }
            Err(e) => self.error = format!("Gagal: {e}"),
        }
    }
}

impl eframe::App for UnlockApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(300));
        let unlocked = session::is_unlocked(self.session);

        // Menunggu service memeriksa password.
        if let State::Waiting(t) = self.state {
            if unlocked {
                self.state = State::Success(Instant::now());
            } else if t.elapsed() > Duration::from_secs(6) {
                session::clear_my_unlock();
                self.error = "Password salah.".into();
                self.state = State::Input;
            }
        }
        if let State::Success(t) = self.state {
            if t.elapsed() > Duration::from_secs(2) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("🔓 Buka kunci sementara");
            ui.label(RichText::new("Khusus dosen / asisten lab.").color(GRAY));
            ui.add_space(10.0);

            if let State::Success(_) = self.state {
                ui.label(RichText::new(format!("Berhasil. Komputer terbuka sampai {}.", clock_after(self.minutes))).size(17.0).color(GREEN));
                return;
            }
            if unlocked && !matches!(self.state, State::Waiting(_)) {
                let left = session::my_unlock_until()
                    .map(|u| u.saturating_sub(unlock::now_unix()).div_ceil(60))
                    .unwrap_or(0);
                ui.label(RichText::new(format!("Komputer sedang terbuka sampai {}.", clock_after(left))).size(17.0).color(GREEN));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button(RichText::new("🔒 Kunci sekarang").size(16.0)).clicked() {
                        session::clear_my_unlock();
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if ui.button("Tutup").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                return;
            }
            if self.cfg.unlock_salt.is_empty() {
                ui.label(RichText::new("Password buka-kunci belum diatur oleh admin.").color(RED));
                ui.label("Atur di aplikasi LabLock Admin > Lainnya.");
                if ui.button("Tutup").clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                return;
            }

            let waiting = matches!(self.state, State::Waiting(_));
            ui.label("Password");
            let r = ui.add_enabled(
                !waiting,
                egui::TextEdit::singleline(&mut self.password).password(true).desired_width(f32::INFINITY),
            );
            if !waiting && self.password.is_empty() && !r.has_focus() {
                r.request_focus();
            }
            ui.label("Lama dibuka");
            ui.horizontal(|ui| {
                for m in [15u64, 30, 60, 120] {
                    ui.selectable_value(&mut self.minutes, m, format!("{m} menit"));
                }
            });
            ui.add_space(6.0);
            if !self.error.is_empty() {
                ui.label(RichText::new(&self.error).color(RED));
            }
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                if waiting {
                    ui.spinner();
                    ui.label("Memeriksa…");
                } else {
                    if (ui.add_enabled(!self.password.is_empty(), egui::Button::new(RichText::new("Buka kunci").strong())).clicked() || enter)
                        && !self.password.is_empty()
                    {
                        self.try_unlock();
                    }
                    if ui.button("Batal").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            });
        });
    }
}
