//! Pengaturan registry & Windows yang dipakai LabLock.
use crate::config::{Config, DATA_DIR, INSTALL_DIR, LOG_DIR};
use crate::util::run;
use winreg::enums::*;
use winreg::RegKey;

const EXPLORER_POL: &str = r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer";
const SYSTEM_POL: &str = r"Software\Microsoft\Windows\CurrentVersion\Policies\System";
const INSTALLER_POL: &str = r"Software\Policies\Microsoft\Windows\Installer";
const STORE_POL: &str = r"Software\Policies\Microsoft\WindowsStore";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const MARKER_KEY: &str = r"Software\LabLock";
pub const TASK_NAME: &str = "LabLock Agent";

// SID universal (tidak tergantung bahasa Windows).
const SID_ADMINS: &str = "*S-1-5-32-544";
const SID_SYSTEM: &str = "*S-1-5-18";
const SID_USERS: &str = "*S-1-5-32-545";

pub fn agent_path() -> String {
    format!(r"{INSTALL_DIR}\lablock-agent.exe")
}

fn set_dword(root: &RegKey, path: &str, name: &str, val: u32) -> std::io::Result<()> {
    let (k, _) = root.create_subkey(path)?;
    k.set_value(name, &val)
}

fn del_value(root: &RegKey, path: &str, name: &str) {
    if let Ok(k) = root.open_subkey_with_flags(path, KEY_SET_VALUE) {
        let _ = k.delete_value(name);
    }
}

// ---------------------------------------------------------------- tingkat komputer (admin)

/// Blokir instalasi MSI oleh pengguna biasa dan Microsoft Store.
pub fn apply_machine_policies() -> Vec<String> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let mut log = vec![];
    let mut set = |path: &str, name: &str, v: u32, what: &str| match set_dword(&hklm, path, name, v) {
        Ok(_) => log.push(format!("  [OK] {what}")),
        Err(e) => log.push(format!("  [GAGAL] {what}: {e}")),
    };
    // 1 = installer hanya boleh untuk aplikasi yang dikelola admin
    set(INSTALLER_POL, "DisableMSI", 1, "Blokir instalasi .msi oleh pengguna biasa");
    set(INSTALLER_POL, "DisableUserInstalls", 1, "Blokir instalasi per-pengguna");
    set(STORE_POL, "RemoveWindowsStore", 1, "Matikan Microsoft Store (Windows Education/Enterprise)");
    log
}

pub fn remove_machine_policies() {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    del_value(&hklm, INSTALLER_POL, "DisableMSI");
    del_value(&hklm, INSTALLER_POL, "DisableUserInstalls");
    del_value(&hklm, STORE_POL, "RemoveWindowsStore");
}

/// Jalankan agen otomatis untuk setiap pengguna yang login.
pub fn register_autostart() -> Vec<String> {
    let mut log = vec![];
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    match hklm
        .create_subkey(RUN_KEY)
        .and_then(|(k, _)| k.set_value("LabLock", &format!("\"{}\"", agent_path())))
    {
        Ok(_) => log.push("  [OK] Agen berjalan otomatis saat login".into()),
        Err(e) => log.push(format!("  [GAGAL] Run key: {e}")),
    }

    // Versi lama memakai Task Scheduler; kini diganti service SYSTEM.
    let _ = run("schtasks", &["/Delete", "/F", "/TN", TASK_NAME]);
    log
}

pub fn unregister_autostart() {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    del_value(&hklm, RUN_KEY, "LabLock");
    let _ = run("schtasks", &["/Delete", "/F", "/TN", TASK_NAME]);
}

/// Konfigurasi hanya bisa diubah admin; folder proyek bisa ditulisi mahasiswa.
pub fn set_folder_permissions(cfg: &Config) -> Vec<String> {
    let mut log = vec![];
    let (ok, out) = run(
        "icacls",
        &[
            DATA_DIR,
            "/inheritance:r",
            "/grant:r",
            &format!("{SID_ADMINS}:(OI)(CI)F"),
            "/grant:r",
            &format!("{SID_SYSTEM}:(OI)(CI)F"),
            "/grant:r",
            &format!("{SID_USERS}:(OI)(CI)RX"),
        ],
    );
    log.push(if ok {
        format!("  [OK] {DATA_DIR} hanya bisa diubah admin")
    } else {
        format!("  [GAGAL] izin {DATA_DIR}: {}", out.trim())
    });

    // Log aktivitas hanya bisa dibaca admin.
    let _ = std::fs::create_dir_all(LOG_DIR);
    let (ok, out) = run(
        "icacls",
        &[
            LOG_DIR,
            "/inheritance:r",
            "/grant:r",
            &format!("{SID_ADMINS}:(OI)(CI)F"),
            "/grant:r",
            &format!("{SID_SYSTEM}:(OI)(CI)F"),
        ],
    );
    log.push(if ok {
        format!("  [OK] Log aktivitas: {LOG_DIR} (hanya admin)")
    } else {
        format!("  [GAGAL] izin {LOG_DIR}: {}", out.trim())
    });

    match std::fs::create_dir_all(&cfg.project_folder) {
        Ok(_) => {
            let (ok, out) = run(
                "icacls",
                &[&cfg.project_folder, "/grant", &format!("{SID_USERS}:(OI)(CI)M")],
            );
            log.push(if ok {
                format!("  [OK] Folder proyek siap: {}", cfg.project_folder)
            } else {
                format!("  [GAGAL] izin folder proyek: {}", out.trim())
            });
        }
        Err(e) => log.push(format!("  [GAGAL] buat folder proyek {}: {e}", cfg.project_folder)),
    }
    log
}

// ---------------------------------------------------------------- tingkat pengguna (agen)

/// Pembatasan Explorer untuk pengguna yang sedang login (HKCU).
/// Dipanggil berkala oleh agen, jadi jika dihapus akan dipasang lagi.
pub fn apply_user_policies(cfg: &Config) {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let _ = set_dword(&hkcu, EXPLORER_POL, "NoRun", 1);
    let _ = set_dword(&hkcu, EXPLORER_POL, "NoControlPanel", 1);
    let _ = set_dword(&hkcu, EXPLORER_POL, "NoFolderOptions", 1);
    let _ = set_dword(&hkcu, SYSTEM_POL, "DisableTaskMgr", 1);
    let _ = set_dword(&hkcu, SYSTEM_POL, "DisableRegistryTools", 1);

    let drives_mask = match (cfg.hide_other_drives, cfg.project_drive()) {
        (true, Some(d)) => 0x03FF_FFFFu32 & !(1u32 << (d as u32 - 'A' as u32)),
        _ => 0,
    };
    if drives_mask != 0 {
        let _ = set_dword(&hkcu, EXPLORER_POL, "NoDrives", drives_mask);
        let _ = set_dword(&hkcu, EXPLORER_POL, "NoViewOnDrive", drives_mask);
    } else {
        del_value(&hkcu, EXPLORER_POL, "NoDrives");
        del_value(&hkcu, EXPLORER_POL, "NoViewOnDrive");
    }
    let _ = set_dword(&hkcu, MARKER_KEY, "Applied", 1);
}

/// Hapus pembatasan HKCU (untuk admin / saat LabLock dinonaktifkan).
/// Hanya menghapus jika sebelumnya dipasang oleh LabLock.
pub fn clear_user_policies() {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let applied = hkcu
        .open_subkey(MARKER_KEY)
        .and_then(|k| k.get_value::<u32, _>("Applied"))
        .unwrap_or(0);
    if applied != 1 {
        return;
    }
    for n in ["NoRun", "NoControlPanel", "NoFolderOptions", "NoDrives", "NoViewOnDrive"] {
        del_value(&hkcu, EXPLORER_POL, n);
    }
    for n in ["DisableTaskMgr", "DisableRegistryTools"] {
        del_value(&hkcu, SYSTEM_POL, n);
    }
    let _ = set_dword(&hkcu, MARKER_KEY, "Applied", 0);
}
