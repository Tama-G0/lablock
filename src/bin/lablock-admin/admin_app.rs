//! Aplikasi admin (butuh hak administrator).
use crate::theme::{self, *};
use eframe::egui::{self, Color32, RichText, Stroke};
use lablock::activity_log::Entry;
use lablock::admin;
use lablock::config::{Config, CONFIG_PATH, LOG_DIR};
use lablock::util;
use std::time::{Duration, Instant};

pub fn main() {
    // Minta hak administrator (muncul jendela UAC) bila belum.
    if !util::is_elevated() && relaunch_as_admin() {
        return;
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("LabLock Admin - PSDKU Polnep Sukamara")
            .with_inner_size([1040.0, 700.0])
            .with_min_inner_size([860.0, 560.0])
            .with_icon(theme::window_icon()),
        ..Default::default()
    };
    let _ = eframe::run_native("LabLock Admin", options, Box::new(|cc| Ok(Box::new(App::new(cc)))));
}

fn relaunch_as_admin() -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let Ok(exe) = std::env::current_exe() else { return false };
    let exe = util::wide(&exe.to_string_lossy());
    let verb = util::wide("runas");
    let r = unsafe {
        ShellExecuteW(None, PCWSTR(verb.as_ptr()), PCWSTR(exe.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL)
    };
    r.0 as isize > 32
}

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Beranda,
    FolderAkun,
    Aplikasi,
    Tampilan,
    Log,
    Lainnya,
}

#[derive(Default)]
struct Inputs {
    exempt: String,
    allowed: String,
    denied: String,
    blocked: String,
    shell: String,
}

struct App {
    logo: egui::TextureHandle,
    installed: bool,
    cfg: Config,
    saved: Config,
    service: Option<bool>,
    log_entries: Vec<Entry>,
    log_filter: String,
    log_loaded: bool,
    tab: Tab,
    inputs: Inputs,
    messages: Vec<(bool, String)>,
    check_path: String,
    check_result: Option<(bool, String)>,
    confirm_uninstall: bool,
    imported_key: Option<String>,
    pw1: String,
    pw2: String,
    pw_set: bool,
    last_refresh: Instant,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::setup(&cc.egui_ctx);
        let installed = admin::is_installed();
        let pw_set = installed && admin::unlock_password_set(&Config::load().unwrap_or_default());
        let cfg = if installed { Config::load().unwrap_or_default() } else { admin::initial_config() };
        let mut app = App {
            logo: theme::load_logo(&cc.egui_ctx),
            installed,
            saved: cfg.clone(),
            cfg,
            service: None,
            log_entries: vec![],
            log_filter: String::new(),
            log_loaded: false,
            tab: Tab::Beranda,
            inputs: Inputs::default(),
            messages: vec![],
            check_path: String::new(),
            check_result: None,
            confirm_uninstall: false,
            imported_key: None,
            pw1: String::new(),
            pw2: String::new(),
            pw_set,
            last_refresh: Instant::now() - Duration::from_secs(60),
        };
        if !util::is_elevated() {
            app.say(false, "Aplikasi tidak berjalan sebagai administrator. Perubahan tidak bisa disimpan.");
        }
        app
    }

    fn dirty(&self) -> bool {
        self.cfg.to_commented_toml() != self.saved.to_commented_toml()
    }

    fn reload(&mut self) {
        self.installed = admin::is_installed();
        self.pw_set = self.installed && admin::unlock_password_set(&Config::load().unwrap_or_default());
        if self.installed {
            if let Ok(c) = Config::load() {
                self.cfg = c.clone();
                self.saved = c;
            }
        }
    }

    fn say(&mut self, ok: bool, msg: impl Into<String>) {
        self.messages.push((ok, msg.into()));
        let n = self.messages.len();
        if n > 200 {
            self.messages.drain(..n - 200);
        }
    }

    fn save(&mut self) {
        match admin::save(&self.cfg) {
            Ok(m) => {
                self.saved = self.cfg.clone();
                self.say(true, m);
            }
            Err(e) => self.say(false, e),
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.last_refresh.elapsed() > Duration::from_secs(3) {
            self.service = admin::service_running();
            self.last_refresh = Instant::now();
        }
        ctx.request_repaint_after(Duration::from_secs(3));

        self.header(ctx);
        self.footer(ctx);

        if !self.installed {
            egui::CentralPanel::default()
                .frame(egui::Frame::none().fill(BG).inner_margin(20.0))
                .show(ctx, |ui| egui::ScrollArea::vertical().show(ui, |ui| self.install_page(ui)));
            return;
        }

        self.nav(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin { left: 22.0, right: 22.0, top: 18.0, bottom: 8.0 }))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.tab {
                    Tab::Beranda => self.home_page(ui),
                    Tab::FolderAkun => self.folder_page(ui),
                    Tab::Aplikasi => self.apps_page(ui),
                    Tab::Tampilan => self.appearance_page(ui),
                    Tab::Log => self.log_page(ui),
                    Tab::Lainnya => self.other_page(ui),
                });
            });
    }
}

// ---------------------------------------------------------------- kerangka

impl App {
    fn header(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("header")
            .exact_height(78.0)
            .frame(egui::Frame::none().fill(NAVY).inner_margin(egui::Margin::symmetric(18.0, 10.0)))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    theme::logo(ui, &self.logo, 56.0);
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.add_space(4.0);
                        ui.label(RichText::new(&self.saved.institution_name).color(Color32::WHITE).strong().size(17.5));
                        ui.label(RichText::new(format!("LabLock Admin  ·  {}", self.saved.lab_name)).color(CYAN).size(14.0));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let size = egui::vec2(ui.available_width(), 32.0);
                        ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if !self.installed {
                                pill(ui, "Belum dipasang", Color32::WHITE, Color32::from_rgb(90, 105, 125));
                                return;
                            }
                            if self.saved.enabled {
                                pill(ui, "🔒 Penguncian aktif", GREEN, GREEN_BG);
                            } else {
                                pill(ui, "⏸ Penguncian nonaktif", AMBER, AMBER_BG);
                            }
                            match self.service {
                                Some(true) => pill(ui, "Service berjalan", Color32::WHITE, Color32::from_rgb(28, 80, 130)),
                                Some(false) => pill(ui, "Service berhenti", RED, RED_BG),
                                None => pill(ui, "Service belum terpasang", RED, RED_BG),
                            }
                        });
                    });
                });
            });
    }

    fn nav(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("nav")
            .resizable(false)
            .exact_width(200.0)
            .frame(egui::Frame::none().fill(Color32::WHITE).stroke(Stroke::new(1.0_f32, BORDER)).inner_margin(12.0))
            .show(ctx, |ui| {
                ui.add_space(6.0);
                ui.label(RichText::new("MENU").size(12.0).color(MUTED).strong());
                ui.add_space(2.0);
                for (t, label) in [
                    (Tab::Beranda, "🏠   Beranda"),
                    (Tab::FolderAkun, "📁   Folder & Akun"),
                    (Tab::Aplikasi, "📦   Aplikasi"),
                    (Tab::Tampilan, "🖼   Tampilan"),
                    (Tab::Log, "📋   Log Aktivitas"),
                    (Tab::Lainnya, "⚙   Lainnya"),
                ] {
                    let sel = self.tab == t;
                    let text = RichText::new(label).size(15.0).color(if sel { Color32::WHITE } else { TEXT });
                    let btn = egui::Button::new(text)
                        .fill(if sel { NAVY } else { Color32::TRANSPARENT })
                        .stroke(Stroke::NONE)
                        .rounding(8.0)
                        .min_size(egui::vec2(176.0, 38.0));
                    if ui.add(btn).clicked() {
                        self.tab = t;
                        if t == Tab::Log {
                            self.log_loaded = false;
                        }
                    }
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.label(RichText::new("LabLock v0.1").size(12.0).color(MUTED));
                });
            });
    }

    fn footer(&mut self, ctx: &egui::Context) {
        let dirty = self.installed && self.dirty();
        egui::TopBottomPanel::bottom("footer")
            .frame(egui::Frame::none().fill(Color32::WHITE).stroke(Stroke::new(1.0_f32, BORDER)).inner_margin(egui::Margin::symmetric(16.0, 8.0)))
            .show(ctx, |ui| {
                if dirty {
                    egui::Frame::none().fill(AMBER_BG).rounding(8.0).inner_margin(8.0).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Ada perubahan yang belum disimpan.").color(AMBER).strong());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.add(primary("💾  Simpan perubahan", GREEN)).clicked() {
                                    self.save();
                                }
                                if ui.button("Batalkan").clicked() {
                                    self.cfg = self.saved.clone();
                                }
                            });
                        });
                    });
                }
                let last = self.messages.last().cloned();
                ui.horizontal(|ui| match last {
                    Some((ok, m)) => {
                        ui.label(RichText::new(if ok { "✔" } else { "✖" }).color(if ok { GREEN } else { RED }));
                        ui.label(RichText::new(m).color(if ok { TEXT } else { RED }));
                        if self.messages.len() > 1 {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.menu_button(RichText::new("Riwayat").color(MUTED), |ui| {
                                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                                        for (ok, l) in self.messages.iter().rev() {
                                            ui.label(RichText::new(l).color(if *ok { TEXT } else { RED }).monospace());
                                        }
                                    });
                                });
                            });
                        }
                    }
                    None => {
                        ui.label(RichText::new("Siap.").color(MUTED));
                    }
                });
            });
    }
}

// ---------------------------------------------------------------- halaman

impl App {
    fn page_title(ui: &mut egui::Ui, title: &str, sub: &str) {
        ui.label(RichText::new(title).size(24.0).strong().color(NAVY));
        if !sub.is_empty() {
            ui.label(RichText::new(sub).color(MUTED));
        }
        ui.add_space(10.0);
    }

    fn install_page(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.set_max_width(720.0);
            ui.add_space(6.0);
            theme::logo(ui, &self.logo, 96.0);
            ui.label(RichText::new("Pasang LabLock di komputer ini").size(24.0).strong().color(NAVY));
            ui.label(RichText::new("Atur hal berikut, lalu klik Pasang. Semua pengaturan bisa diubah kapan saja setelahnya.").color(MUTED));
            ui.add_space(12.0);
        });
        ui.vertical_centered(|ui| {
            ui.set_max_width(720.0);
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                theme::notice(ui, "⚠  Pastikan akun mahasiswa bertipe Standard User, bukan Administrator. Tanpa itu, penguncian bisa dibongkar.", AMBER, AMBER_BG);
                card(ui, "1. Folder proyek mahasiswa", "Satu-satunya folder yang boleh dibuka mahasiswa. Sebaiknya di drive D:.", |ui| {
                    folder_field(ui, &mut self.cfg.project_folder);
                });
                card(ui, "2. Akun yang tidak dikunci", "Akun admin/dosen. Akun Anda sudah otomatis ditambahkan.", |ui| {
                    list_editor(ui, "exempt", &mut self.cfg.exempt_users, &mut self.inputs.exempt, Pick::None, "Nama akun Windows");
                });
                card(ui, "3. Pilihan", "", |ui| {
                    ui.checkbox(&mut self.cfg.require_identity, "Minta NIM dan nama setiap kali mahasiswa login");
                    ui.add_enabled(self.cfg.require_identity, egui::Checkbox::new(&mut self.cfg.per_student_folder, "Buat subfolder sendiri untuk setiap mahasiswa (berdasarkan NIM)"));
                    ui.checkbox(&mut self.cfg.allow_exe_in_project_folder, "Izinkan menjalankan .exe di folder proyek (untuk kuliah pemrograman)");
                });
                ui.horizontal(|ui| {
                    let ok = !self.cfg.project_folder.trim().is_empty();
                    if ui.add_enabled(ok, primary("🔒   Pasang LabLock", NAVY).min_size(egui::vec2(220.0, 44.0))).clicked() {
                        self.do_install();
                    }
                    if ui.add(egui::Button::new("📥  Import pengaturan dari file…").min_size(egui::vec2(0.0, 44.0)))
                        .on_hover_text("Pakai pengaturan yang diexport dari PC lab lain")
                        .clicked()
                    {
                        self.import_for_install();
                    }
                });
            });
        });
    }

    fn do_install(&mut self) {
        self.say(true, "Memasang LabLock…");
        let (success, log) = admin::install(&self.cfg);
        for l in log {
            let bad = l.contains("[GAGAL]");
            self.say(!bad, l);
        }
        if success {
            if let Some(k) = self.imported_key.take() {
                if let Err(e) = admin::store_imported_key(&k) {
                    self.say(false, e);
                }
            }
            self.say(true, "Selesai. Logout lalu login dengan akun mahasiswa untuk menguji.");
            self.reload();
        }
    }

    fn import_for_install(&mut self) {
        let Some(f) = rfd::FileDialog::new().add_filter("Pengaturan LabLock", &["toml"]).pick_file() else { return };
        match admin::read_export(&f.display().to_string()) {
            Ok((mut cfg, key)) => {
                let me = util::current_user();
                if !me.is_empty() && !cfg.is_exempt_user(&me) {
                    cfg.exempt_users.push(me);
                }
                self.cfg = cfg;
                self.imported_key = key;
                self.say(true, format!("Pengaturan dari {} dimuat. Periksa lalu klik Pasang.", f.display()));
            }
            Err(e) => self.say(false, e),
        }
    }

    fn home_page(&mut self, ui: &mut egui::Ui) {
        Self::page_title(ui, "Beranda", "Ringkasan penguncian komputer ini.");
        let on = self.saved.enabled;
        egui::Frame::none()
            .fill(if on { NAVY } else { Color32::from_rgb(120, 72, 10) })
            .rounding(12.0)
            .inner_margin(20.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(if on { "🔒  Komputer ini DIKUNCI" } else { "⏸  Penguncian DIMATIKAN" }).size(22.0).strong().color(Color32::WHITE));
                        ui.label(RichText::new(if on {
                            "Mahasiswa hanya bisa memakai aplikasi yang sudah diinstal dan folder proyeknya."
                        } else {
                            "Semua pembatasan dicabut sampai penguncian diaktifkan lagi."
                        }).color(CYAN));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let b = if on { primary("⏸  Nonaktifkan", ORANGE) } else { primary("▶  Aktifkan", GREEN) };
                        if ui.add(b.min_size(egui::vec2(160.0, 42.0))).clicked() {
                            self.cfg.enabled = !on;
                            self.save();
                        }
                    });
                });
            });
        ui.add_space(12.0);

        if !self.log_loaded {
            self.log_entries = admin::recent_log(2000);
            self.log_loaded = true;
        }
        let today = today_prefix();
        let blocked_today = self.log_entries.iter().filter(|e| e.time.starts_with(&today) && e.program != "-").count();
        let logins_today = self.log_entries.iter().filter(|e| e.time.starts_with(&today) && e.reason == "Login mahasiswa").count();

        ui.columns(3, |cols| {
            stat(&mut cols[0], "Diblokir hari ini", &blocked_today.to_string(), RED);
            stat(&mut cols[1], "Login mahasiswa hari ini", &logins_today.to_string(), TEAL);
            stat(&mut cols[2], "Service pengunci", match self.service {
                Some(true) => "Berjalan",
                Some(false) => "Berhenti",
                None => "Tidak ada",
            }, if self.service == Some(true) { GREEN } else { RED });
        });
        ui.add_space(10.0);

        card(ui, "Pengaturan saat ini", "", |ui| {
            egui::Grid::new("summary").num_columns(2).spacing([28.0, 10.0]).show(ui, |ui| {
                let row = |ui: &mut egui::Ui, k: &str, v: String| {
                    ui.label(RichText::new(k).color(MUTED));
                    ui.label(RichText::new(v).strong());
                    ui.end_row();
                };
                let s = &self.saved;
                row(ui, "Folder proyek", if s.per_student_folder && s.require_identity {
                    format!("{}\\<NIM>", s.project_folder.trim_end_matches('\\'))
                } else {
                    s.project_folder.clone()
                });
                row(ui, "Identitas (NIM) saat login", yes_no(s.require_identity, "Wajib", "Tidak"));
                row(ui, "Akun tidak dikunci", s.exempt_users.join(", "));
                row(ui, "Exe di folder proyek", yes_no(s.allow_exe_in_project_folder, "Diizinkan", "Diblokir"));
                row(ui, "Drive lain", yes_no(s.hide_other_drives, "Disembunyikan", "Terlihat"));
                row(ui, "Tampilan desktop", yes_no(s.lock_appearance, "Dikunci", "Bebas"));
                row(ui, "Buka kunci sementara", yes_no(self.pw_set, "Siap (Ctrl+Alt+Shift+L)", "Password belum diatur"));
            });
        });
        theme::notice(ui, "⚠  Pastikan akun mahasiswa bertipe Standard User, bukan Administrator.", AMBER, AMBER_BG);
    }

    fn folder_page(&mut self, ui: &mut egui::Ui) {
        Self::page_title(ui, "Folder & Akun", "Folder yang boleh dibuka mahasiswa dan siapa saja yang tidak dikunci.");
        card(ui, "Folder proyek mahasiswa", "Jendela File Explorer yang membuka lokasi lain akan dikembalikan ke folder ini.", |ui| {
            folder_field(ui, &mut self.cfg.project_folder);
            ui.checkbox(&mut self.cfg.allow_exe_in_project_folder, "Izinkan menjalankan .exe di folder proyek (untuk kuliah pemrograman)");
            ui.checkbox(&mut self.cfg.hide_other_drives, "Sembunyikan drive lain di File Explorer dan dialog Open/Save");
        });
        card(ui, "Identitas mahasiswa", "Layar \"Masukkan NIM dan nama\" muncul setiap kali mahasiswa login. NIM ikut tercatat di Log Aktivitas.", |ui| {
            ui.checkbox(&mut self.cfg.require_identity, "Minta NIM dan nama saat login");
            ui.add_enabled_ui(self.cfg.require_identity, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Panjang minimal NIM");
                    ui.add(egui::DragValue::new(&mut self.cfg.nim_min_length).range(1..=20));
                });
                ui.checkbox(&mut self.cfg.per_student_folder, "Buat subfolder sendiri untuk setiap mahasiswa");
                if self.cfg.per_student_folder {
                    ui.label(RichText::new(format!(
                        "File Explorer mahasiswa dikunci ke {}\\<NIM>",
                        self.cfg.project_folder.trim_end_matches('\\')
                    )).color(TEAL));
                }
            });
        });
        card(ui, "Akun yang tidak dikunci", "Admin/dosen. Program yang dijalankan \"Run as administrator\" juga tidak dikunci.", |ui| {
            list_editor(ui, "exempt", &mut self.cfg.exempt_users, &mut self.inputs.exempt, Pick::None, "Nama akun Windows");
        });
    }

    fn apps_page(&mut self, ui: &mut egui::Ui) {
        Self::page_title(ui, "Aplikasi", "Aplikasi apa saja yang boleh dan tidak boleh dijalankan mahasiswa.");
        card(ui, "Folder aplikasi yang diizinkan", "Program hanya boleh berjalan dari folder ini. Tanda * berarti nama folder apa saja.", |ui| {
            list_editor(ui, "allowed", &mut self.cfg.allowed_paths, &mut self.inputs.allowed, Pick::Folder, "C:\\Folder\\Aplikasi\\");
        });
        card(ui, "Program yang selalu diblokir", "Nama file .exe, misal regedit.exe", |ui| {
            list_editor(ui, "blocked", &mut self.cfg.blocked_programs, &mut self.inputs.blocked, Pick::ExeName, "nama.exe");
        });
        card(ui, "Diblokir jika dibuka dari Start Menu", "Tetap boleh dipakai oleh aplikasi lain, misal terminal di VS Code.", |ui| {
            list_editor(ui, "shell", &mut self.cfg.blocked_from_shell, &mut self.inputs.shell, Pick::ExeName, "nama.exe");
        });
        card(ui, "", "", |ui| {
            ui.collapsing(RichText::new("Lanjutan: folder yang tetap diblokir").strong().color(NAVY), |ui| {
                ui.label(RichText::new("Folder di dalam C:\\Windows yang bisa ditulisi mahasiswa.").color(MUTED));
                list_editor(ui, "denied", &mut self.cfg.denied_paths, &mut self.inputs.denied, Pick::Folder, "C:\\Windows\\Temp\\");
            });
        });
    }

    fn appearance_page(&mut self, ui: &mut egui::Ui) {
        Self::page_title(ui, "Tampilan", "Identitas instansi dan tampilan desktop mahasiswa.");
        card(ui, "Identitas instansi", "Tampil di layar login mahasiswa, jendela buka-kunci, dan pesan blokir.", |ui| {
            egui::Grid::new("inst").num_columns(2).spacing([12.0, 10.0]).show(ui, |ui| {
                ui.label("Nama instansi");
                ui.add(egui::TextEdit::singleline(&mut self.cfg.institution_name).desired_width(460.0));
                ui.end_row();
                ui.label("Nama laboratorium");
                ui.add(egui::TextEdit::singleline(&mut self.cfg.lab_name).desired_width(460.0));
                ui.end_row();
            });
        });
        card(ui, "Kunci tampilan desktop", "Mahasiswa tidak bisa mengganti wallpaper, tema, pengaturan layar, dan taskbar.", |ui| {
            ui.checkbox(&mut self.cfg.lock_appearance, "Kunci wallpaper, tema, tampilan, dan taskbar");
        });
        card(ui, "Wallpaper lab", "Opsional. Dipasang di semua akun mahasiswa. Simpan gambar di folder yang bisa dibaca semua akun, misal C:\\Windows\\Web\\Wallpaper\\.", |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.cfg.wallpaper).desired_width(420.0).hint_text("(tidak dipakai)"));
                if ui.button("Pilih gambar…").clicked() {
                    if let Some(f) = rfd::FileDialog::new().add_filter("Gambar", &["jpg", "jpeg", "png", "bmp"]).pick_file() {
                        self.cfg.wallpaper = f.display().to_string();
                    }
                }
                if !self.cfg.wallpaper.is_empty() && ui.button("Hapus").clicked() {
                    self.cfg.wallpaper.clear();
                }
            });
            if !self.cfg.wallpaper.is_empty() && !std::path::Path::new(&self.cfg.wallpaper).exists() {
                ui.label(RichText::new("File gambar tidak ditemukan.").color(RED));
            }
        });
    }

    fn log_page(&mut self, ui: &mut egui::Ui) {
        if !self.log_loaded {
            self.log_entries = admin::recent_log(2000);
            self.log_loaded = true;
        }
        Self::page_title(ui, "Log Aktivitas", "Program yang diblokir, login mahasiswa, dan buka-kunci: kapan, di mana, dan oleh siapa.");
        let today = today_prefix();
        let n_today = self.log_entries.iter().filter(|e| e.time.starts_with(&today) && e.program != "-").count();
        ui.horizontal(|ui| {
            pill(ui, &format!("Hari ini: {n_today} diblokir"), RED, RED_BG);
            pill(ui, &format!("{} catatan", self.log_entries.len()), NAVY, TEAL_LIGHT);
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.log_filter).desired_width(300.0).hint_text("🔍  Cari NIM, nama, program, tanggal…"));
            if ui.button("↻  Muat ulang").clicked() {
                self.log_loaded = false;
            }
            if ui.button("📂  Buka folder log").on_hover_text("File .csv bisa dibuka di Excel").clicked() {
                let _ = std::process::Command::new("explorer.exe").arg(LOG_DIR).spawn();
            }
        });
        ui.add_space(8.0);
        let rows: Vec<&Entry> = self.log_entries.iter().filter(|e| e.matches(&self.log_filter)).take(500).collect();
        card(ui, "", "", |ui| {
            if rows.is_empty() {
                ui.label(RichText::new("Belum ada aktivitas.").color(MUTED));
                return;
            }
            egui::ScrollArea::horizontal().show(ui, |ui| {
                egui::Grid::new("log").striped(true).num_columns(5).spacing([18.0, 8.0]).show(ui, |ui| {
                    for h in ["Waktu", "Komputer", "Mahasiswa", "Program / Kejadian", "Lokasi"] {
                        ui.label(RichText::new(h).strong().color(NAVY));
                    }
                    ui.end_row();
                    for e in rows {
                        ui.label(RichText::new(&e.time).color(MUTED));
                        ui.label(&e.computer);
                        ui.label(if e.student.is_empty() { format!("({})", e.user) } else { e.student.clone() });
                        if e.program == "-" {
                            ui.label(RichText::new(&e.reason).color(TEAL).strong());
                            ui.label("");
                        } else {
                            ui.label(RichText::new(format!("⛔ {}", e.program)).color(RED)).on_hover_text(&e.reason);
                            ui.label(RichText::new(&e.path).color(MUTED));
                        }
                        ui.end_row();
                    }
                });
            });
        });
    }

    fn other_page(&mut self, ui: &mut egui::Ui) {
        Self::page_title(ui, "Lainnya", "Buka kunci sementara, export/import, dan perawatan.");
        card(ui, "🔓  Password buka kunci sementara", "Di PC mahasiswa, dosen menekan Ctrl+Alt+Shift+L lalu mengetik password ini untuk membuka kunci selama 15 menit sampai 2 jam. Kunci aktif lagi otomatis.", |ui| {
            if self.pw_set {
                pill(ui, "✔ Password sudah diatur", GREEN, GREEN_BG);
            } else {
                pill(ui, "Belum diatur", AMBER, AMBER_BG);
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.pw1).password(true).desired_width(190.0).hint_text("Password baru"));
                ui.add(egui::TextEdit::singleline(&mut self.pw2).password(true).desired_width(190.0).hint_text("Ulangi password"));
                if ui.add_enabled(!self.pw1.is_empty(), primary("Simpan password", NAVY)).clicked() {
                    self.set_password();
                }
            });
        });
        card(ui, "🔁  Export / Import pengaturan", "Atur satu PC, export ke file (misal ke flashdisk), lalu import di PC lab lain. Password buka-kunci ikut terbawa, jadi simpan file dengan aman.", |ui| {
            ui.horizontal(|ui| {
                if ui.button("📤  Export pengaturan…").clicked() {
                    self.export();
                }
                if ui.button("📥  Import pengaturan…").clicked() {
                    self.import();
                }
            });
        });
        card(ui, "🔍  Cek program", "Apakah sebuah program boleh dijalankan mahasiswa dengan pengaturan saat ini?", |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.check_path).desired_width(400.0).hint_text("C:\\path\\program.exe"));
                if ui.button("Pilih file…").clicked() {
                    if let Some(f) = rfd::FileDialog::new().add_filter("Program", &["exe"]).pick_file() {
                        self.check_path = f.display().to_string();
                    }
                }
                if ui.add_enabled(!self.check_path.trim().is_empty(), primary("Cek", TEAL)).clicked() {
                    self.check_result = Some(admin::check_program(&self.cfg, self.check_path.trim()));
                }
            });
            if let Some((ok, msg)) = &self.check_result {
                if *ok {
                    pill(ui, &format!("✔ {msg}"), GREEN, GREEN_BG);
                } else {
                    pill(ui, &format!("⛔ {msg}"), RED, RED_BG);
                }
            }
        });
        card(ui, "🔔  Notifikasi & pemeriksaan", "", |ui| {
            ui.checkbox(&mut self.cfg.show_notification, "Tampilkan pesan ke mahasiswa saat program diblokir");
            ui.horizontal(|ui| {
                ui.label("Interval pemeriksaan");
                ui.add(egui::Slider::new(&mut self.cfg.check_interval_ms, 200..=3000).suffix(" ms"));
            });
        });
        card(ui, "📄  File konfigurasi", "", |ui| {
            ui.horizontal(|ui| {
                ui.monospace(CONFIG_PATH);
                if ui.button("Buka di Notepad").clicked() {
                    let _ = std::process::Command::new("notepad.exe").arg(CONFIG_PATH).spawn();
                }
                if ui.button("Muat ulang").clicked() {
                    self.reload();
                    self.say(true, "Konfigurasi dimuat ulang dari file.");
                }
            });
        });
        card(ui, "🗑  Hapus LabLock", "Sebaiknya nonaktifkan dulu dan biarkan akun mahasiswa login sekali agar pembatasan per akun ikut dicabut.", |ui| {
            if !self.confirm_uninstall {
                if ui.add(egui::Button::new(RichText::new("Uninstall LabLock…").color(RED)).stroke(Stroke::new(1.0_f32, RED))).clicked() {
                    self.confirm_uninstall = true;
                }
            } else {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Yakin menghapus LabLock dari komputer ini?").strong().color(RED));
                    if ui.add(primary("Ya, hapus", RED)).clicked() {
                        let (_, log) = admin::uninstall();
                        for l in log {
                            self.say(true, l);
                        }
                        self.confirm_uninstall = false;
                        self.cfg = admin::initial_config();
                        self.saved = self.cfg.clone();
                        self.installed = false;
                    }
                    if ui.button("Batal").clicked() {
                        self.confirm_uninstall = false;
                    }
                });
            }
        });
    }

    fn set_password(&mut self) {
        if self.pw1 != self.pw2 {
            self.say(false, "Password tidak sama.");
            return;
        }
        let pw = std::mem::take(&mut self.pw1);
        self.pw2.clear();
        let mut saved = self.saved.clone();
        match admin::set_unlock_password(&mut saved, &pw) {
            Ok(m) => {
                self.cfg.unlock_salt = saved.unlock_salt.clone();
                self.saved.unlock_salt = saved.unlock_salt;
                self.pw_set = true;
                self.say(true, m);
            }
            Err(e) => self.say(false, e),
        }
    }

    fn export(&mut self) {
        if self.dirty() {
            self.say(false, "Simpan perubahan dulu sebelum export.");
            return;
        }
        let Some(f) = rfd::FileDialog::new()
            .set_file_name("lablock-pengaturan.toml")
            .add_filter("Pengaturan LabLock", &["toml"])
            .save_file()
        else {
            return;
        };
        match admin::export_to(&self.saved, &f.display().to_string()) {
            Ok(m) => self.say(true, m),
            Err(e) => self.say(false, e),
        }
    }

    fn import(&mut self) {
        let Some(f) = rfd::FileDialog::new().add_filter("Pengaturan LabLock", &["toml"]).pick_file() else { return };
        match admin::import_from(&f.display().to_string()) {
            Ok((_, m)) => {
                self.reload();
                self.say(true, m);
            }
            Err(e) => self.say(false, e),
        }
    }
}

// ---------------------------------------------------------------- komponen

fn today_prefix() -> String {
    lablock::activity_log::now_string()[..10].to_string()
}

fn yes_no(v: bool, yes: &str, no: &str) -> String {
    if v { yes } else { no }.to_string()
}

fn stat(ui: &mut egui::Ui, label: &str, value: &str, color: Color32) {
    egui::Frame::none()
        .fill(Color32::WHITE)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(10.0)
        .inner_margin(14.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(label).color(MUTED));
            ui.label(RichText::new(value).size(26.0).strong().color(color));
        });
}

fn folder_field(ui: &mut egui::Ui, value: &mut String) {
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(value).desired_width(420.0));
        if ui.button("📁  Pilih folder…").clicked() {
            if let Some(f) = rfd::FileDialog::new().pick_folder() {
                *value = f.display().to_string();
            }
        }
    });
}

#[derive(PartialEq)]
enum Pick {
    None,
    Folder,
    ExeName,
}

fn list_editor(ui: &mut egui::Ui, id: &str, items: &mut Vec<String>, input: &mut String, pick: Pick, hint: &str) {
    let mut remove = None;
    if items.is_empty() {
        ui.label(RichText::new("(kosong)").color(MUTED));
    }
    ui.horizontal_wrapped(|ui| {
        for (i, it) in items.iter().enumerate() {
            ui.push_id((id, i), |ui| {
                egui::Frame::none()
                    .fill(TEAL_LIGHT)
                    .rounding(14.0)
                    .inner_margin(egui::Margin { left: 10.0, right: 4.0, top: 2.0, bottom: 2.0 })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(it).color(NAVY));
                            let x = egui::Button::new(RichText::new("✖").size(11.0).color(MUTED)).frame(false);
                            if ui.add(x).on_hover_text("Hapus").clicked() {
                                remove = Some(i);
                            }
                        });
                    });
            });
        }
    });
    if let Some(i) = remove {
        items.remove(i);
    }
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        let resp = ui.add(egui::TextEdit::singleline(input).desired_width(300.0).hint_text(hint));
        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let mut add: Option<String> = None;
        if ui.button("➕  Tambah").clicked() || enter {
            add = Some(input.trim().to_string());
        }
        match pick {
            Pick::Folder => {
                if ui.button("📁  Pilih folder…").clicked() {
                    if let Some(f) = rfd::FileDialog::new().pick_folder() {
                        add = Some(format!("{}\\", f.display().to_string().trim_end_matches('\\')));
                    }
                }
            }
            Pick::ExeName => {
                if ui.button("Pilih .exe…").clicked() {
                    if let Some(f) = rfd::FileDialog::new().add_filter("Program", &["exe"]).pick_file() {
                        add = f.file_name().map(|n| n.to_string_lossy().to_lowercase());
                    }
                }
            }
            Pick::None => {}
        }
        if let Some(v) = add.filter(|v| !v.is_empty()) {
            if !items.iter().any(|x| x.eq_ignore_ascii_case(&v)) {
                items.push(v);
            }
            input.clear();
        }
    });
}
