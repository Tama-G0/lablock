use serde::{Deserialize, Serialize};
use std::path::Path;

pub const DATA_DIR: &str = r"C:\ProgramData\LabLock";
pub const CONFIG_PATH: &str = r"C:\ProgramData\LabLock\config.toml";
pub const INSTALL_DIR: &str = r"C:\Program Files\LabLock";
pub const LOG_DIR: &str = r"C:\ProgramData\LabLock\logs";
pub const SERVICE_NAME: &str = "LabLock";
/// Folder rahasia (hanya admin & SYSTEM): kunci password buka-kunci.
pub const SECRET_DIR: &str = r"C:\ProgramData\LabLock\secret";
pub const UNLOCK_KEY_PATH: &str = r"C:\ProgramData\LabLock\secret\unlock.key";
/// Mutex global yang dibuat service; agen memakainya untuk tahu service berjalan.
pub const SERVICE_MUTEX: &str = "Global\\LabLockService";

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    pub enabled: bool,
    pub project_folder: String,
    pub exempt_users: Vec<String>,
    pub allowed_paths: Vec<String>,
    pub denied_paths: Vec<String>,
    pub allow_exe_in_project_folder: bool,
    pub blocked_programs: Vec<String>,
    pub blocked_from_shell: Vec<String>,
    pub hide_other_drives: bool,
    pub show_notification: bool,
    pub check_interval_ms: u64,
    pub require_identity: bool,
    pub nim_min_length: usize,
    pub per_student_folder: bool,
    pub lock_appearance: bool,
    pub wallpaper: String,
    pub unlock_salt: String,
    pub institution_name: String,
    pub lab_name: String,
}

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

impl Default for Config {
    fn default() -> Self {
        Config {
            enabled: true,
            project_folder: r"D:\Proyek".into(),
            exempt_users: strings(&["Administrator"]),
            allowed_paths: strings(&[
                r"C:\Windows\",
                r"C:\Program Files\",
                r"C:\Program Files (x86)\",
                r"C:\Users\*\AppData\Local\Microsoft\OneDrive\",
            ]),
            // Folder di dalam C:\Windows yang bisa ditulisi pengguna biasa.
            denied_paths: strings(&[
                r"C:\Windows\Temp\",
                r"C:\Windows\Tasks\",
                r"C:\Windows\tracing\",
                r"C:\Windows\System32\Tasks\",
                r"C:\Windows\System32\spool\drivers\color\",
                r"C:\Windows\SysWOW64\Tasks\",
            ]),
            allow_exe_in_project_folder: false,
            blocked_programs: strings(&[
                "regedit.exe",
                "taskmgr.exe",
                "mmc.exe",
                "msiexec.exe",
                "mshta.exe",
                "control.exe",
                "systemsettings.exe",
                "winget.exe",
                "appinstaller.exe",
                "winstore.app.exe",
                "windowsterminal.exe",
                "wt.exe",
                "powershell_ise.exe",
            ]),
            blocked_from_shell: strings(&[
                "cmd.exe",
                "powershell.exe",
                "pwsh.exe",
                "wscript.exe",
                "cscript.exe",
            ]),
            hide_other_drives: true,
            show_notification: true,
            check_interval_ms: 500,
            require_identity: true,
            nim_min_length: 5,
            per_student_folder: true,
            lock_appearance: true,
            wallpaper: String::new(),
            unlock_salt: String::new(),
            institution_name: "PSDKU Politeknik Negeri Pontianak di Kabupaten Sukamara".into(),
            lab_name: "Laboratorium Komputer".into(),
        }
    }
}

impl Config {
    pub fn load() -> Result<Config, String> {
        if !Path::new(CONFIG_PATH).exists() {
            return Err(format!("{CONFIG_PATH} belum ada (LabLock belum dipasang)"));
        }
        let text = std::fs::read_to_string(CONFIG_PATH)
            .map_err(|e| format!("tidak bisa membaca {CONFIG_PATH}: {e}"))?;
        toml::from_str(&text).map_err(|e| format!("format {CONFIG_PATH} salah: {e}"))
    }

    pub fn modified_time() -> Option<std::time::SystemTime> {
        std::fs::metadata(CONFIG_PATH).ok()?.modified().ok()
    }

    pub fn exists() -> bool {
        Path::new(CONFIG_PATH).exists()
    }

    /// Tulis konfigurasi lengkap dengan komentar penjelasan (Bahasa Indonesia).
    pub fn write_with_comments(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(DATA_DIR)?;
        std::fs::write(CONFIG_PATH, self.to_commented_toml())
    }

    pub fn to_commented_toml(&self) -> String {
        fn list(v: &[String]) -> String {
            let items: Vec<String> = v.iter().map(|s| format!("    '{s}',")).collect();
            format!("[\n{}\n]", items.join("\n"))
        }
        format!(
            r#"# ================================================================
#  Konfigurasi LabLock
#  Setelah diubah, simpan file ini. Agen membaca ulang otomatis
#  dalam beberapa detik (tidak perlu restart).
#  Gunakan tanda kutip tunggal '...' untuk path Windows.
# ================================================================

# true = penguncian aktif, false = semua pembatasan dimatikan
enabled = {enabled}

# Satu-satunya folder yang boleh dibuka mahasiswa di File Explorer.
# Disarankan di drive lain (misal D:) agar drive C: bisa disembunyikan.
project_folder = '{project}'

# Akun yang TIDAK dikunci (admin/dosen). Tulis nama akun Windows.
# Proses yang dijalankan "Run as administrator" juga tidak dikunci.
exempt_users = {exempt}

# Program hanya boleh berjalan dari folder-folder ini
# (tempat aplikasi yang sudah diinstal admin).
# Jika ada aplikasi resmi yang terpasang di folder lain
# (misal C:\Users\...\AppData\Local\Programs\...), tambahkan di sini.
# Tanda * berarti "nama folder apa saja", misal C:\Users\*\AppData\...
allowed_paths = {allowed}

# Pengecualian: folder di dalam allowed_paths yang tetap diblokir
# karena bisa ditulisi oleh mahasiswa.
denied_paths = {denied}

# true = mahasiswa boleh menjalankan .exe di folder proyek
# (perlu untuk kuliah pemrograman yang menghasilkan .exe).
# Risiko: mahasiswa bisa menyalin aplikasi portable ke folder proyek.
allow_exe_in_project_folder = {allow_proj}

# Program yang selalu ditutup (nama file .exe, huruf kecil).
blocked_programs = {blocked}

# Program yang ditutup hanya jika dibuka langsung dari Start/Run/Explorer.
# Jika dibuka oleh aplikasi lain (misal terminal di VS Code, compiler
# di Code::Blocks) tetap diizinkan.
blocked_from_shell = {blocked_shell}

# Sembunyikan & blokir akses ke semua drive selain drive folder proyek
# di File Explorer dan dialog Open/Save.
hide_other_drives = {hide}

# Tampilkan pesan saat sebuah program diblokir.
show_notification = {notify}

# Seberapa sering pemeriksaan dilakukan (milidetik).
check_interval_ms = {interval}

# ---------------------------------------------------------------- Identitas
# Tampilkan layar "Masukkan NIM dan Nama" setiap kali mahasiswa login.
# NIM dicatat di log aktivitas.
require_identity = {identity}

# Panjang minimal NIM.
nim_min_length = {nim_len}

# Setiap mahasiswa mendapat subfolder sendiri: <project_folder>\<NIM>.
# File Explorer dikunci ke subfolder itu. (Butuh require_identity = true.)
per_student_folder = {per_student}

# ---------------------------------------------------------------- Tampilan
# Nama instansi dan laboratorium yang tampil di layar login & pesan.
institution_name = '{institution}'
lab_name = '{lab}'

# Kunci wallpaper, tema, tampilan, dan taskbar.
lock_appearance = {lock_app}

# Wallpaper lab (kosongkan jika tidak dipakai), misal 'C:\Windows\Web\Wallpaper\lab.jpg'.
# Simpan gambar di folder yang bisa dibaca semua akun.
wallpaper = '{wallpaper}'

# ---------------------------------------------------------------- Buka kunci sementara
# Diisi otomatis saat admin mengatur password buka-kunci. Jangan diubah manual.
unlock_salt = '{salt}'
"#,
            enabled = self.enabled,
            project = self.project_folder,
            exempt = list(&self.exempt_users),
            allowed = list(&self.allowed_paths),
            denied = list(&self.denied_paths),
            allow_proj = self.allow_exe_in_project_folder,
            blocked = list(&self.blocked_programs),
            blocked_shell = list(&self.blocked_from_shell),
            hide = self.hide_other_drives,
            notify = self.show_notification,
            interval = self.check_interval_ms,
            identity = self.require_identity,
            nim_len = self.nim_min_length,
            per_student = self.per_student_folder,
            lock_app = self.lock_appearance,
            wallpaper = self.wallpaper,
            salt = self.unlock_salt,
            institution = self.institution_name.replace('\'', "`"),
            lab = self.lab_name.replace('\'', "`"),
        )
    }

    pub fn is_exempt_user(&self, user: &str) -> bool {
        self.exempt_users.iter().any(|u| u.eq_ignore_ascii_case(user))
    }

    /// Apakah file program `exe_path` boleh dijalankan?
    pub fn is_program_allowed(&self, exe_path: &str) -> bool {
        use crate::util::is_inside;
        if self.denied_paths.iter().any(|d| is_inside(exe_path, d)) {
            return false;
        }
        if self.allow_exe_in_project_folder && is_inside(exe_path, &self.project_folder) {
            return true;
        }
        self.allowed_paths.iter().any(|a| is_inside(exe_path, a))
    }

    pub fn is_blocked_name(&self, exe_name: &str) -> bool {
        self.blocked_programs.iter().any(|b| b.eq_ignore_ascii_case(exe_name))
    }

    pub fn is_blocked_from_shell(&self, exe_name: &str) -> bool {
        self.blocked_from_shell.iter().any(|b| b.eq_ignore_ascii_case(exe_name))
    }

    /// Alasan program diblokir, atau None jika diizinkan.
    /// `path` = lokasi file program (None jika tidak bisa dibaca).
    pub fn block_reason(&self, name: &str, parent: &str, path: Option<&str>) -> Option<String> {
        if self.is_blocked_name(name) {
            return Some("Program ini tidak diizinkan di laboratorium.".into());
        }
        if self.is_blocked_from_shell(name) && parent.eq_ignore_ascii_case("explorer.exe") {
            return Some("Program ini tidak boleh dibuka langsung.".into());
        }
        match path {
            Some(p) if !self.is_program_allowed(p) => {
                Some("Hanya aplikasi yang sudah diinstal admin yang boleh dijalankan.".into())
            }
            _ => None,
        }
    }

    /// Folder yang boleh dibuka mahasiswa: subfolder NIM bila diaktifkan.
    pub fn effective_project_folder(&self, nim: Option<&str>) -> String {
        let root = self.project_folder.trim().trim_end_matches('\\').to_string();
        match nim.map(sanitize_nim) {
            Some(n) if self.per_student_folder && self.require_identity && !n.is_empty() => {
                format!("{root}\\{n}")
            }
            _ => root,
        }
    }

    pub fn valid_nim(&self, nim: &str) -> bool {
        let n = nim.trim();
        n.len() >= self.nim_min_length.max(1) && n.len() <= 30 && sanitize_nim(n) == n
    }

    /// Huruf drive folder proyek (misal 'D'), jika ada.
    pub fn project_drive(&self) -> Option<char> {
        let c = self.project_folder.trim().chars().next()?;
        if c.is_ascii_alphabetic() && self.project_folder.trim().chars().nth(1) == Some(':') {
            Some(c.to_ascii_uppercase())
        } else {
            None
        }
    }
}

/// NIM hanya boleh huruf, angka, '-', '_' dan '.' (dipakai sebagai nama folder).
pub fn sanitize_nim(nim: &str) -> String {
    nim.trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .collect::<String>()
        .trim_matches('.')
        .to_string()
}
