//! lablock-admin.exe — aplikasi admin LabLock dengan tampilan jendela.
#![windows_subsystem = "windows"]

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    gui::main();
}

#[cfg(windows)]
mod gui {
    use eframe::egui::{self, Color32, RichText};
    use lablock::admin;
    use lablock::activity_log::Entry;
    use lablock::config::{Config, CONFIG_PATH, LOG_DIR};
    use lablock::util;
    use std::time::{Duration, Instant};

    const GREEN: Color32 = Color32::from_rgb(22, 128, 61);
    const ORANGE: Color32 = Color32::from_rgb(194, 110, 0);
    const RED: Color32 = Color32::from_rgb(185, 28, 28);
    const GRAY: Color32 = Color32::from_rgb(100, 100, 100);

    pub fn main() {
        // Minta hak administrator (muncul jendela UAC) bila belum.
        if !util::is_elevated() && relaunch_as_admin() {
            return;
        }
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title("LabLock Admin")
                .with_inner_size([900.0, 640.0])
                .with_min_inner_size([720.0, 480.0]),
            ..Default::default()
        };
        let _ = eframe::run_native(
            "LabLock Admin",
            options,
            Box::new(|cc| Ok(Box::new(App::new(cc)))),
        );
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
        installed: bool,
        cfg: Config,
        saved: Config,
        agent: bool,
        service: Option<bool>,
        log_entries: Vec<Entry>,
        log_filter: String,
        log_loaded: bool,
        tab: Tab,
        inputs: Inputs,
        log: Vec<(bool, String)>,
        check_path: String,
        check_result: Option<(bool, String)>,
        confirm_uninstall: bool,
        last_refresh: Instant,
    }

    impl App {
        fn new(cc: &eframe::CreationContext<'_>) -> Self {
            cc.egui_ctx.set_visuals(egui::Visuals::light());
            let mut style = (*cc.egui_ctx.style()).clone();
            style.spacing.item_spacing = egui::vec2(8.0, 8.0);
            style.spacing.button_padding = egui::vec2(10.0, 5.0);
            for (ts, font) in style.text_styles.iter_mut() {
                font.size = match ts {
                    egui::TextStyle::Heading => 22.0,
                    egui::TextStyle::Small => 12.0,
                    _ => 15.0,
                };
            }
            cc.egui_ctx.set_style(style);

            let installed = admin::is_installed();
            let cfg = if installed { Config::load().unwrap_or_default() } else { admin::initial_config() };
            let mut app = App {
                installed,
                saved: cfg.clone(),
                cfg,
                agent: false,
                service: None,
                log_entries: vec![],
                log_filter: String::new(),
                log_loaded: false,
                tab: Tab::Beranda,
                inputs: Inputs::default(),
                log: vec![],
                check_path: String::new(),
                check_result: None,
                confirm_uninstall: false,
                last_refresh: Instant::now() - Duration::from_secs(60),
            };
            if !util::is_elevated() {
                app.log.push((false, "Aplikasi tidak berjalan sebagai administrator. Perubahan tidak bisa disimpan.".into()));
            }
            app
        }

        fn dirty(&self) -> bool {
            self.cfg.to_commented_toml() != self.saved.to_commented_toml()
        }

        fn reload(&mut self) {
            self.installed = admin::is_installed();
            if self.installed {
                if let Ok(c) = Config::load() {
                    self.cfg = c.clone();
                    self.saved = c;
                }
            }
        }

        fn push_log(&mut self, ok: bool, msg: impl Into<String>) {
            self.log.push((ok, msg.into()));
            let n = self.log.len();
            if n > 200 {
                self.log.drain(..n - 200);
            }
        }

        fn save(&mut self) {
            match admin::save(&self.cfg) {
                Ok(m) => {
                    self.saved = self.cfg.clone();
                    self.push_log(true, m);
                }
                Err(e) => self.push_log(false, e),
            }
        }
    }

    impl eframe::App for App {
        fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
            if self.last_refresh.elapsed() > Duration::from_secs(3) {
                self.agent = admin::agent_running();
                self.service = admin::service_running();
                self.last_refresh = Instant::now();
            }
            ctx.request_repaint_after(Duration::from_secs(3));

            // ---------- Header
            egui::TopBottomPanel::top("header").show(ctx, |ui| {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.heading("🔒 LabLock Admin");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (txt, col) = if !self.installed {
                            ("BELUM DIPASANG", GRAY)
                        } else if self.saved.enabled {
                            ("PENGUNCIAN AKTIF", GREEN)
                        } else {
                            ("PENGUNCIAN NONAKTIF", ORANGE)
                        };
                        ui.label(RichText::new(txt).strong().color(col));
                        if self.installed {
                            let (t, c) = match self.service {
                                Some(true) => ("Service: berjalan •", GRAY),
                                Some(false) => ("Service: BERHENTI •", RED),
                                None => ("Service: belum terpasang •", RED),
                            };
                            ui.label(RichText::new(t).color(c));
                        }
                    });
                });
                ui.add_space(4.0);
            });

            // ---------- Log & tombol simpan
            egui::TopBottomPanel::bottom("footer").resizable(true).default_height(120.0).show(ctx, |ui| {
                ui.add_space(4.0);
                if self.installed {
                    ui.horizontal(|ui| {
                        let dirty = self.dirty();
                        if ui.add_enabled(dirty, egui::Button::new(RichText::new("💾 Simpan perubahan").strong())).clicked() {
                            self.save();
                        }
                        if ui.add_enabled(dirty, egui::Button::new("↺ Batalkan")).clicked() {
                            self.cfg = self.saved.clone();
                        }
                        if dirty {
                            ui.label(RichText::new("Ada perubahan yang belum disimpan").color(ORANGE));
                        }
                    });
                    ui.separator();
                }
                egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                    if self.log.is_empty() {
                        ui.label(RichText::new("Riwayat aktivitas akan muncul di sini.").color(GRAY));
                    }
                    for (ok, l) in &self.log {
                        ui.label(RichText::new(l).color(if *ok { Color32::DARK_GRAY } else { RED }).monospace());
                    }
                });
            });

            if !self.installed {
                egui::CentralPanel::default().show(ctx, |ui| self.install_page(ui));
                return;
            }

            // ---------- Menu samping
            egui::SidePanel::left("nav").resizable(false).exact_width(170.0).show(ctx, |ui| {
                ui.add_space(8.0);
                for (t, label) in [
                    (Tab::Beranda, "🏠  Beranda"),
                    (Tab::FolderAkun, "📁  Folder & Akun"),
                    (Tab::Aplikasi, "📦  Aplikasi"),
                    (Tab::Log, "📋  Log Aktivitas"),
                    (Tab::Lainnya, "⚙  Lainnya"),
                ] {
                    if ui.add_sized([150.0, 32.0], egui::SelectableLabel::new(self.tab == t, label)).clicked() {
                        self.tab = t;
                    }
                }
            });

            egui::CentralPanel::default().show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                    Tab::Beranda => self.home_page(ui),
                    Tab::FolderAkun => self.folder_page(ui),
                    Tab::Aplikasi => self.apps_page(ui),
                    Tab::Log => self.log_page(ui),
                    Tab::Lainnya => self.other_page(ui),
                });
            });
        }
    }

    // ---------------------------------------------------------------- halaman

    impl App {
        fn install_page(&mut self, ui: &mut egui::Ui) {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.heading("Pasang LabLock di komputer ini");
                ui.label("Atur dua hal di bawah, lalu klik Pasang. Pengaturan lain bisa diubah kapan saja setelahnya.");
                ui.add_space(8.0);
                warn_standard_user(ui);
                ui.add_space(8.0);
                section(ui, "1. Folder proyek mahasiswa", "Satu-satunya folder yang boleh dibuka mahasiswa. Sebaiknya di drive D:.");
                folder_field(ui, &mut self.cfg.project_folder);
                ui.add_space(8.0);
                section(ui, "2. Akun yang tidak dikunci", "Akun admin/dosen. Akun Anda sudah otomatis ditambahkan.");
                list_editor(ui, "exempt", &mut self.cfg.exempt_users, &mut self.inputs.exempt, Pick::None, "Nama akun Windows");
                ui.add_space(8.0);
                ui.checkbox(&mut self.cfg.allow_exe_in_project_folder, "Izinkan menjalankan .exe di folder proyek (untuk kuliah pemrograman)");
                ui.add_space(12.0);
                let ok = !self.cfg.project_folder.trim().is_empty();
                if ui.add_enabled(ok, egui::Button::new(RichText::new("🔒  Pasang LabLock").size(18.0).strong()).min_size(egui::vec2(220.0, 40.0))).clicked() {
                    self.push_log(true, "Memasang LabLock...");
                    let (success, log) = admin::install(&self.cfg);
                    for l in log {
                        let bad = l.contains("[GAGAL]");
                        self.push_log(!bad, l);
                    }
                    if success {
                        self.push_log(true, "Selesai. Logout lalu login dengan akun mahasiswa untuk menguji.");
                        self.reload();
                    }
                }
            });
        }

        fn home_page(&mut self, ui: &mut egui::Ui) {
            ui.heading("Beranda");
            ui.add_space(6.0);
            egui::Frame::group(ui.style()).inner_margin(16.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let on = self.saved.enabled;
                ui.label(RichText::new(if on { "Komputer ini sedang DIKUNCI untuk mahasiswa." } else { "Penguncian sedang DIMATIKAN." }).size(18.0).strong().color(if on { GREEN } else { ORANGE }));
                ui.add_space(6.0);
                let (label, target) = if on { ("⏸  Nonaktifkan sementara", false) } else { ("▶  Aktifkan penguncian", true) };
                if ui.add(egui::Button::new(RichText::new(label).size(17.0)).min_size(egui::vec2(240.0, 38.0))).clicked() {
                    self.cfg.enabled = target;
                    self.save();
                }
            });
            ui.add_space(10.0);
            egui::Grid::new("summary").num_columns(2).spacing([20.0, 8.0]).show(ui, |ui| {
                ui.label(RichText::new("Folder proyek").strong());
                ui.label(&self.saved.project_folder);
                ui.end_row();
                ui.label(RichText::new("Akun tidak dikunci").strong());
                ui.label(self.saved.exempt_users.join(", "));
                ui.end_row();
                ui.label(RichText::new("Exe di folder proyek").strong());
                ui.label(if self.saved.allow_exe_in_project_folder { "Diizinkan" } else { "Diblokir" });
                ui.end_row();
                ui.label(RichText::new("Drive lain").strong());
                ui.label(if self.saved.hide_other_drives { "Disembunyikan" } else { "Terlihat" });
                ui.end_row();
                ui.label(RichText::new("Service pengunci").strong());
                match self.service {
                    Some(true) => ui.label(RichText::new("Berjalan (tidak bisa ditutup mahasiswa)").color(GREEN)),
                    Some(false) => ui.label(RichText::new("Berhenti. Klik Simpan/Aktifkan atau pasang ulang.").color(RED)),
                    None => ui.label(RichText::new("Belum terpasang. Pasang ulang LabLock.").color(RED)),
                };
                ui.end_row();
            });
            ui.add_space(10.0);
            warn_standard_user(ui);
        }

        fn folder_page(&mut self, ui: &mut egui::Ui) {
            ui.heading("Folder & Akun");
            section(ui, "Folder proyek mahasiswa", "Jendela File Explorer yang membuka lokasi lain akan dikembalikan ke folder ini.");
            folder_field(ui, &mut self.cfg.project_folder);
            ui.checkbox(&mut self.cfg.allow_exe_in_project_folder, "Izinkan menjalankan .exe di folder proyek (untuk kuliah pemrograman)");
            ui.checkbox(&mut self.cfg.hide_other_drives, "Sembunyikan drive lain di File Explorer dan dialog Open/Save");
            ui.add_space(10.0);
            section(ui, "Akun yang tidak dikunci", "Admin/dosen. Program yang dijalankan \"Run as administrator\" juga tidak dikunci.");
            list_editor(ui, "exempt", &mut self.cfg.exempt_users, &mut self.inputs.exempt, Pick::None, "Nama akun Windows");
        }

        fn apps_page(&mut self, ui: &mut egui::Ui) {
            ui.heading("Aplikasi");
            section(ui, "Folder aplikasi yang diizinkan", "Program hanya boleh berjalan dari folder-folder ini. Tambahkan folder aplikasi resmi yang terpasang di luar Program Files.");
            list_editor(ui, "allowed", &mut self.cfg.allowed_paths, &mut self.inputs.allowed, Pick::Folder, "C:\\Folder\\Aplikasi\\");
            ui.add_space(8.0);
            section(ui, "Program yang selalu diblokir", "Nama file .exe, misal regedit.exe");
            list_editor(ui, "blocked", &mut self.cfg.blocked_programs, &mut self.inputs.blocked, Pick::ExeName, "nama.exe");
            ui.add_space(8.0);
            section(ui, "Diblokir jika dibuka dari Start Menu", "Tetap boleh dipakai oleh aplikasi lain, misal terminal di VS Code.");
            list_editor(ui, "shell", &mut self.cfg.blocked_from_shell, &mut self.inputs.shell, Pick::ExeName, "nama.exe");
            ui.add_space(8.0);
            ui.collapsing("Lanjutan: folder yang tetap diblokir", |ui| {
                ui.label(RichText::new("Folder di dalam C:\\Windows yang bisa ditulisi mahasiswa.").color(GRAY));
                list_editor(ui, "denied", &mut self.cfg.denied_paths, &mut self.inputs.denied, Pick::Folder, "C:\\Windows\\Temp\\");
            });
        }

        fn log_page(&mut self, ui: &mut egui::Ui) {
            if !self.log_loaded {
                self.log_entries = admin::recent_log(2000);
                self.log_loaded = true;
            }
            ui.heading("Log Aktivitas");
            ui.label(RichText::new("Program yang diblokir: kapan, di komputer mana, dan oleh akun siapa.").color(GRAY));
            let today = self.log_entries.first().map(|_| today_prefix()).unwrap_or_default();
            let n_today = self.log_entries.iter().filter(|e| e.time.starts_with(&today)).count();
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Hari ini: {n_today} diblokir")).strong());
                ui.label(RichText::new(format!("•  Total ditampilkan: {}", self.log_entries.len())).color(GRAY));
            });
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.log_filter).desired_width(280.0).hint_text("Cari akun, program, tanggal…"));
                if ui.button("↻ Muat ulang").clicked() {
                    self.log_loaded = false;
                }
                if ui.button("📂 Buka folder log").on_hover_text("File .csv bisa dibuka di Excel").clicked() {
                    let _ = std::process::Command::new("explorer.exe").arg(LOG_DIR).spawn();
                }
            });
            ui.add_space(6.0);
            let rows: Vec<&Entry> = self.log_entries.iter().filter(|e| e.matches(&self.log_filter)).take(500).collect();
            if rows.is_empty() {
                ui.label(RichText::new("Belum ada program yang diblokir.").color(GRAY));
                return;
            }
            egui::ScrollArea::horizontal().show(ui, |ui| {
                egui::Grid::new("log").striped(true).num_columns(5).spacing([16.0, 6.0]).show(ui, |ui| {
                    for h in ["Waktu", "Komputer", "Akun", "Program", "Lokasi"] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    for e in rows {
                        ui.label(&e.time);
                        ui.label(&e.computer);
                        ui.label(&e.user);
                        ui.label(RichText::new(&e.program).color(RED)).on_hover_text(&e.reason);
                        ui.label(RichText::new(&e.path).color(GRAY));
                        ui.end_row();
                    }
                });
            });
        }

        fn other_page(&mut self, ui: &mut egui::Ui) {
            ui.heading("Lainnya");
            section(ui, "Cek program", "Apakah sebuah program boleh dijalankan mahasiswa dengan pengaturan saat ini?");
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.check_path).desired_width(420.0).hint_text("C:\\path\\program.exe"));
                if ui.button("Pilih file…").clicked() {
                    if let Some(f) = rfd::FileDialog::new().add_filter("Program", &["exe"]).pick_file() {
                        self.check_path = f.display().to_string();
                    }
                }
                if ui.add_enabled(!self.check_path.trim().is_empty(), egui::Button::new("Cek")).clicked() {
                    self.check_result = Some(admin::check_program(&self.cfg, self.check_path.trim()));
                }
            });
            if let Some((ok, msg)) = &self.check_result {
                ui.label(RichText::new(msg).strong().color(if *ok { GREEN } else { RED }));
            }
            ui.add_space(10.0);
            section(ui, "Notifikasi & pemeriksaan", "");
            ui.checkbox(&mut self.cfg.show_notification, "Tampilkan pesan ke mahasiswa saat program diblokir");
            ui.horizontal(|ui| {
                ui.label("Interval pemeriksaan");
                ui.add(egui::Slider::new(&mut self.cfg.check_interval_ms, 200..=3000).suffix(" ms"));
            });
            ui.add_space(10.0);
            section(ui, "File konfigurasi", "");
            ui.horizontal(|ui| {
                ui.monospace(CONFIG_PATH);
                if ui.button("Buka di Notepad").clicked() {
                    let _ = std::process::Command::new("notepad.exe").arg(CONFIG_PATH).spawn();
                }
                if ui.button("Muat ulang").clicked() {
                    self.reload();
                    self.push_log(true, "Konfigurasi dimuat ulang dari file.");
                }
            });
            ui.add_space(14.0);
            ui.separator();
            section(ui, "Hapus LabLock", "Sebaiknya nonaktifkan dulu dan biarkan akun mahasiswa login sekali agar pembatasan per akun ikut dicabut.");
            if !self.confirm_uninstall {
                if ui.button(RichText::new("🗑  Uninstall LabLock…").color(RED)).clicked() {
                    self.confirm_uninstall = true;
                }
            } else {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Yakin menghapus LabLock dari komputer ini?").strong().color(RED));
                    if ui.button(RichText::new("Ya, hapus").color(RED)).clicked() {
                        let (_, log) = admin::uninstall();
                        for l in log {
                            self.push_log(true, l);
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
        }
    }

    // ---------------------------------------------------------------- komponen

    fn today_prefix() -> String {
        lablock::activity_log::now_string()[..10].to_string()
    }

    fn section(ui: &mut egui::Ui, title: &str, desc: &str) {
        ui.add_space(4.0);
        ui.label(RichText::new(title).strong().size(16.0));
        if !desc.is_empty() {
            ui.label(RichText::new(desc).color(GRAY));
        }
    }

    fn warn_standard_user(ui: &mut egui::Ui) {
        egui::Frame::none()
            .fill(Color32::from_rgb(255, 247, 230))
            .rounding(6.0)
            .inner_margin(10.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("⚠ Pastikan akun mahasiswa bertipe Standard User, bukan Administrator. Tanpa itu, penguncian bisa dibongkar.").color(ORANGE));
            });
    }

    fn folder_field(ui: &mut egui::Ui, value: &mut String) {
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(value).desired_width(420.0));
            if ui.button("Pilih folder…").clicked() {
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
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width().min(640.0));
            let mut remove = None;
            if items.is_empty() {
                ui.label(RichText::new("(kosong)").color(GRAY));
            }
            for (i, it) in items.iter().enumerate() {
                ui.push_id((id, i), |ui| {
                    ui.horizontal(|ui| {
                        if ui.small_button("✖").on_hover_text("Hapus").clicked() {
                            remove = Some(i);
                        }
                        ui.label(it);
                    });
                });
            }
            if let Some(i) = remove {
                items.remove(i);
            }
            ui.horizontal(|ui| {
                let resp = ui.add(egui::TextEdit::singleline(input).desired_width(320.0).hint_text(hint));
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let mut add: Option<String> = None;
                if ui.button("Tambah").clicked() || enter {
                    add = Some(input.trim().to_string());
                }
                match pick {
                    Pick::Folder => {
                        if ui.button("Pilih folder…").clicked() {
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
        });
    }
}
