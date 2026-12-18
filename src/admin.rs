//! Logika admin yang dipakai bersama oleh CLI (lablock.exe) dan UI (lablock-admin.exe).
use crate::config::{Config, CONFIG_PATH, DATA_DIR, INSTALL_DIR};
use crate::service::control as svc;
use crate::{activity_log, policy, util};
use std::path::PathBuf;

pub const PROGRAM_FILES: [&str; 4] = ["lablock.exe", "lablock-agent.exe", "lablock-service.exe", "lablock-admin.exe"];
const REQUIRED: [&str; 2] = ["lablock-agent.exe", "lablock-service.exe"];

pub fn is_installed() -> bool {
    Config::exists()
}

pub fn agent_running() -> bool {
    let (_, out) = util::run("tasklist", &["/FI", "IMAGENAME eq lablock-agent.exe", "/NH"]);
    out.to_lowercase().contains("lablock-agent.exe")
}

/// Konfigurasi awal untuk pemasangan baru (atau konfigurasi lama bila ada).
pub fn initial_config() -> Config {
    let mut cfg = Config::load().unwrap_or_default();
    let me = util::current_user();
    if !me.is_empty() && !cfg.is_exempt_user(&me) {
        cfg.exempt_users.push(me);
    }
    cfg
}

/// Pasang LabLock dengan konfigurasi `cfg`. Mengembalikan (berhasil, log).
pub fn install(cfg: &Config) -> (bool, Vec<String>) {
    let mut log = vec![];
    if !util::is_elevated() {
        log.push("Harus dijalankan sebagai administrator.".into());
        return (false, log);
    }
    let mut cfg = cfg.clone();
    cfg.enabled = true;
    cfg.project_folder = cfg.project_folder.trim().trim_end_matches('\\').to_string();

    let Some(here) = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)) else {
        log.push("Tidak bisa menentukan lokasi program.".into());
        return (false, log);
    };
    // Hentikan versi lama agar file .exe bisa ditimpa.
    svc::stop();
    let _ = util::run("taskkill", &["/F", "/IM", "lablock-agent.exe"]);
    std::thread::sleep(std::time::Duration::from_millis(500));
    if let Err(e) = std::fs::create_dir_all(INSTALL_DIR) {
        log.push(format!("[GAGAL] buat {INSTALL_DIR}: {e}"));
        return (false, log);
    }
    for f in PROGRAM_FILES {
        let src = here.join(f);
        let dst = PathBuf::from(INSTALL_DIR).join(f);
        if src == dst {
            continue;
        }
        if !src.exists() {
            if REQUIRED.contains(&f) {
                log.push(format!("[GAGAL] {f} tidak ditemukan di {}", here.display()));
                return (false, log);
            }
            continue;
        }
        match std::fs::copy(&src, &dst) {
            Ok(_) => log.push(format!("[OK] {f} disalin ke {INSTALL_DIR}")),
            Err(e) => {
                log.push(format!("[GAGAL] salin {f}: {e}"));
                return (false, log);
            }
        }
    }

    if let Err(e) = cfg.write_with_comments() {
        log.push(format!("[GAGAL] tulis konfigurasi: {e}"));
        return (false, log);
    }
    log.push(format!("[OK] Konfigurasi ditulis: {CONFIG_PATH}"));
    log.extend(policy::set_folder_permissions(&cfg));
    log.extend(policy::apply_machine_policies());
    log.extend(policy::register_autostart());
    match svc::install_and_start() {
        Ok(_) => log.push("[OK] Service LabLock (SYSTEM) terpasang dan berjalan".into()),
        Err(e) => {
            log.push(format!("[GAGAL] Service LabLock: {e}"));
            return (false, log);
        }
    }
    log.push(format!("Akun yang TIDAK dikunci: {}", cfg.exempt_users.join(", ")));
    log.push(format!("Folder proyek mahasiswa: {}", cfg.project_folder));
    (true, log)
}

/// Simpan konfigurasi yang diubah (berlaku otomatis dalam beberapa detik).
pub fn save(cfg: &Config) -> Result<String, String> {
    if !util::is_elevated() {
        return Err("Harus dijalankan sebagai administrator.".into());
    }
    let old = Config::load().ok();
    cfg.write_with_comments().map_err(|e| format!("Gagal menyimpan: {e}"))?;
    if cfg.enabled {
        policy::apply_machine_policies();
    } else {
        policy::remove_machine_policies();
    }
    if old.map(|o| o.project_folder != cfg.project_folder).unwrap_or(true) {
        policy::set_folder_permissions(cfg);
    }
    Ok("Pengaturan disimpan. Berlaku di semua sesi dalam beberapa detik.".into())
}

pub fn set_enabled(on: bool) -> Result<String, String> {
    let mut cfg = Config::load()?;
    cfg.enabled = on;
    save(&cfg)?;
    Ok(if on {
        "LabLock AKTIF. Berlaku dalam beberapa detik di semua sesi.".into()
    } else {
        "LabLock NONAKTIF. Pembatasan dicabut dalam beberapa detik.".into()
    })
}

pub fn uninstall() -> (bool, Vec<String>) {
    let mut log = vec![];
    if !util::is_elevated() {
        log.push("Harus dijalankan sebagai administrator.".into());
        return (false, log);
    }
    if let Ok(mut cfg) = Config::load() {
        cfg.enabled = false;
        let _ = cfg.write_with_comments();
    }
    svc::uninstall();
    policy::unregister_autostart();
    policy::remove_machine_policies();
    let _ = util::run("taskkill", &["/F", "/IM", "lablock-agent.exe"]);
    std::thread::sleep(std::time::Duration::from_millis(500));
    for f in ["lablock-agent.exe", "lablock-service.exe"] {
        let _ = std::fs::remove_file(PathBuf::from(INSTALL_DIR).join(f));
    }
    let _ = std::fs::remove_dir_all(DATA_DIR);
    log.push("[OK] Service, autostart, kebijakan, konfigurasi, dan log dihapus.".into());
    log.push(format!("Hapus folder {INSTALL_DIR} secara manual jika masih ada."));
    log.push("Catatan: pembatasan per akun mahasiswa dicabut otomatis jika LabLock dinonaktifkan dan akun itu login sekali sebelum uninstall.".into());
    (true, log)
}

/// Apakah program di `path` boleh dijalankan menurut `cfg`?
pub fn check_program(cfg: &Config, path: &str) -> (bool, String) {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    if cfg.is_blocked_name(name) {
        (false, "DIBLOKIR (ada di daftar program diblokir)".into())
    } else if cfg.is_program_allowed(path) {
        if cfg.is_blocked_from_shell(name) {
            (true, "DIIZINKAN hanya jika dibuka oleh aplikasi lain (misal terminal IDE)".into())
        } else {
            (true, "DIIZINKAN".into())
        }
    } else {
        (false, "DIBLOKIR (bukan di folder aplikasi yang diizinkan)".into())
    }
}

/// Some(true) = service berjalan, Some(false) = berhenti, None = belum terpasang.
pub fn service_running() -> Option<bool> {
    svc::is_running()
}

/// Entri log aktivitas terbaru (paling baru di depan).
pub fn recent_log(limit: usize) -> Vec<activity_log::Entry> {
    activity_log::read_recent(limit)
}
