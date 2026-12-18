//! Jendela yang tampil di akun mahasiswa: identitas (NIM) dan buka-kunci sementara.
use crate::theme::{self, *};
use eframe::egui::{self, Color32, RichText, Stroke};
use lablock::config::Config;
use lablock::{activity_log, session, unlock};
use std::time::{Duration, Instant};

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

/// Kolom isian besar dengan label.
fn field(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str, password: bool) -> egui::Response {
    ui.label(RichText::new(label).strong().color(NAVY));
    ui.add(
        egui::TextEdit::singleline(value)
            .hint_text(hint)
            .password(password)
            .font(egui::TextStyle::Heading)
            .margin(egui::vec2(10.0, 8.0))
            .desired_width(f32::INFINITY),
    )
}

fn input_visuals(ui: &mut egui::Ui) {
    let v = ui.visuals_mut();
    v.extreme_bg_color = Color32::from_rgb(246, 248, 251);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(196, 205, 218));
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, TEAL);
    v.selection.stroke = Stroke::new(2.0_f32, TEAL);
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
            .with_always_on_top()
            .with_icon(theme::window_icon()),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "LabLock Identitas",
        options,
        Box::new(|cc| {
            theme::setup(&cc.egui_ctx);
            Ok(Box::new(IdentityApp::new(&cc.egui_ctx)))
        }),
    );
}

struct IdentityApp {
    logo: egui::TextureHandle,
    cfg: Config,
    nim: String,
    name: String,
    error: String,
    done: bool,
    computer: String,
}

impl IdentityApp {
    fn new(ctx: &egui::Context) -> Self {
        IdentityApp {
            logo: theme::load_logo(ctx),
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
            self.error = format!("NIM tidak valid. Minimal {} karakter, hanya huruf dan angka.", self.cfg.nim_min_length);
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
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint_after(Duration::from_secs(1));

        egui::CentralPanel::default().frame(egui::Frame::none().fill(NAVY_DARK)).show(ctx, |ui| {
            let rect = ui.max_rect();
            // Latar: gradasi sederhana navy dengan aksen.
            let p = ui.painter();
            p.rect_filled(rect, 0.0, NAVY_DARK);
            p.circle_filled(rect.left_top() + egui::vec2(rect.width() * 0.15, rect.height() * 0.2), rect.height() * 0.55, Color32::from_rgba_unmultiplied(0, 150, 170, 9));
            p.circle_filled(rect.right_bottom() - egui::vec2(rect.width() * 0.1, rect.height() * 0.1), rect.height() * 0.45, Color32::from_rgba_unmultiplied(242, 106, 0, 7));

            let card_w = 460.0;
            let total_h = 640.0;
            ui.add_space(((rect.height() - total_h) / 2.0).max(16.0));
            ui.vertical_centered(|ui| {
                theme::logo(ui, &self.logo, 120.0);
                ui.add_space(6.0);
                ui.label(RichText::new(&self.cfg.institution_name).size(24.0).strong().color(Color32::WHITE));
                ui.label(RichText::new(&self.cfg.lab_name).size(18.0).color(CYAN));
                ui.add_space(4.0);
                ui.label(RichText::new(format!("{}   ·   Komputer {}", activity_log::pretty_now(), self.computer)).size(14.0).color(Color32::from_gray(190)));
                ui.add_space(18.0);
            });
            ui.horizontal(|ui| {
                ui.add_space(((rect.width() - card_w - 56.0) / 2.0).max(0.0));
                egui::Frame::none()
                    .fill(Color32::WHITE)
                    .rounding(16.0)
                    .inner_margin(28.0)
                    .shadow(egui::epaint::Shadow { offset: egui::vec2(0.0, 10.0), blur: 30.0, spread: 0.0, color: Color32::from_black_alpha(90) })
                    .show(ui, |ui| ui.vertical(|ui| {
                        ui.set_width(card_w);
                        input_visuals(ui);
                        ui.label(RichText::new("Selamat datang 👋").size(22.0).strong().color(NAVY));
                        ui.label(RichText::new("Isi identitas Anda untuk mulai memakai komputer ini.").color(MUTED));
                        ui.add_space(14.0);
                        let r1 = field(ui, "NIM", &mut self.nim, "contoh: 3202216001", false);
                        if self.nim.is_empty() && self.name.is_empty() && !r1.has_focus() {
                            r1.request_focus();
                        }
                        ui.add_space(6.0);
                        let r2 = field(ui, "Nama lengkap", &mut self.name, "Nama sesuai KTM", false);
                        let enter = (r1.lost_focus() || r2.lost_focus()) && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        ui.add_space(8.0);
                        if !self.error.is_empty() {
                            theme::notice(ui, &format!("⚠  {}", self.error), RED, RED_BG);
                        }
                        ui.add_space(4.0);
                        let btn = primary("Mulai", ORANGE).min_size(egui::vec2(card_w, 48.0));
                        if ui.add(btn).clicked() || enter {
                            self.submit(ctx);
                        }
                    }));
            });
            ui.add_space(18.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Aktivitas di komputer ini dicatat. Gunakan sesuai tata tertib laboratorium.").size(13.0).color(Color32::from_gray(160)));
            });
        });
    }
}

// ---------------------------------------------------------------- buka kunci

pub fn unlock_main() {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("LabLock - Buka Kunci Sementara")
            .with_inner_size([480.0, 420.0])
            .with_resizable(false)
            .with_always_on_top()
            .with_icon(theme::window_icon()),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "LabLock Buka Kunci",
        options,
        Box::new(|cc| {
            theme::setup(&cc.egui_ctx);
            Ok(Box::new(UnlockApp::new(&cc.egui_ctx)))
        }),
    );
}

enum State {
    Input,
    Waiting(Instant),
    Success(Instant),
}

struct UnlockApp {
    logo: egui::TextureHandle,
    cfg: Config,
    session: u32,
    password: String,
    minutes: u64,
    state: State,
    error: String,
}

impl UnlockApp {
    fn new(ctx: &egui::Context) -> Self {
        UnlockApp {
            logo: theme::load_logo(ctx),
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

        egui::TopBottomPanel::top("head")
            .frame(egui::Frame::none().fill(NAVY).inner_margin(egui::Margin::symmetric(16.0, 12.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    theme::logo(ui, &self.logo, 44.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Buka Kunci Sementara").size(18.0).strong().color(Color32::WHITE));
                        ui.label(RichText::new(&self.cfg.lab_name).size(13.0).color(CYAN));
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG).inner_margin(16.0))
            .show(ctx, |ui| {
                card(ui, "", "", |ui| {
                    input_visuals(ui);
                    self.body(ui, ctx, unlocked);
                });
            });
    }
}

impl UnlockApp {
    fn body(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, unlocked: bool) {
        let close = |ctx: &egui::Context| ctx.send_viewport_cmd(egui::ViewportCommand::Close);

        if let State::Success(_) = self.state {
            ui.add_space(10.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("✔").size(40.0).color(GREEN));
                ui.label(RichText::new(format!("Terbuka sampai pukul {}", clock_after(self.minutes))).size(18.0).strong().color(GREEN));
            });
            return;
        }
        if unlocked && !matches!(self.state, State::Waiting(_)) {
            let left = session::my_unlock_until()
                .map(|u| u.saturating_sub(unlock::now_unix()).div_ceil(60))
                .unwrap_or(0);
            pill(ui, &format!("🔓 Terbuka sampai pukul {} ({left} menit lagi)", clock_after(left)), GREEN, GREEN_BG);
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if ui.add(primary("🔒  Kunci sekarang", NAVY).min_size(egui::vec2(180.0, 40.0))).clicked() {
                    session::clear_my_unlock();
                    close(ctx);
                }
                if ui.add(egui::Button::new("Tutup").min_size(egui::vec2(90.0, 40.0))).clicked() {
                    close(ctx);
                }
            });
            return;
        }
        if self.cfg.unlock_salt.is_empty() {
            theme::notice(ui, "Password buka-kunci belum diatur oleh admin. Atur di LabLock Admin > Lainnya.", AMBER, AMBER_BG);
            if ui.button("Tutup").clicked() {
                close(ctx);
            }
            return;
        }

        ui.label(RichText::new("Khusus dosen / asisten laboratorium.").color(MUTED));
        ui.add_space(6.0);
        let waiting = matches!(self.state, State::Waiting(_));
        let r = ui.add_enabled_ui(!waiting, |ui| field(ui, "Password", &mut self.password, "", true)).inner;
        if !waiting && self.password.is_empty() && !r.has_focus() {
            r.request_focus();
        }
        ui.add_space(6.0);
        ui.label(RichText::new("Lama dibuka").strong().color(NAVY));
        ui.horizontal(|ui| {
            for m in [15u64, 30, 60, 120] {
                let sel = self.minutes == m;
                let b = egui::Button::new(RichText::new(format!("{m} menit")).color(if sel { Color32::WHITE } else { TEXT }))
                    .fill(if sel { TEAL } else { Color32::from_rgb(234, 239, 245) })
                    .rounding(16.0);
                if ui.add(b).clicked() {
                    self.minutes = m;
                }
            }
        });
        ui.add_space(8.0);
        if !self.error.is_empty() {
            theme::notice(ui, &format!("⚠  {}", self.error), RED, RED_BG);
        }
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        ui.horizontal(|ui| {
            if waiting {
                ui.spinner();
                ui.label("Memeriksa password…");
                return;
            }
            let go = ui.add_enabled(!self.password.is_empty(), primary("🔓  Buka kunci", ORANGE).min_size(egui::vec2(170.0, 40.0))).clicked();
            if (go || enter) && !self.password.is_empty() {
                self.try_unlock();
            }
            if ui.add(egui::Button::new("Batal").min_size(egui::vec2(90.0, 40.0))).clicked() {
                close(ctx);
            }
        });
    }
}
