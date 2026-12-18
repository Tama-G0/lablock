//! Agen yang berjalan di sesi setiap pengguna dan menegakkan aturan.
use crate::config::{Config, SERVICE_MUTEX};
use crate::policy;
use crate::procs;
use crate::util::{current_user, file_url_to_path, is_elevated, is_inside, wide};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::core::{Interface, BSTR, PCWSTR, VARIANT};
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcessId};
use windows::Win32::UI::Shell::{IShellWindows, IWebBrowser2, ShellWindows};
use windows::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_TOPMOST,
};

static NOTICE_OPEN: AtomicBool = AtomicBool::new(false);

pub fn run() {
    // Satu agen per sesi login.
    unsafe {
        let name = wide("Local\\LabLockAgent");
        let _m = CreateMutexW(None, true, PCWSTR(name.as_ptr()));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        std::mem::forget(_m);
    }

    let user = current_user();
    let elevated = is_elevated();
    let my_pid = unsafe { GetCurrentProcessId() };
    let my_session = procs::session_of(my_pid).unwrap_or(0);

    let mut cfg: Option<Config> = None;
    let mut cfg_mtime = None;
    let mut last_cfg_check = Instant::now() - Duration::from_secs(60);
    let mut last_policy = Instant::now() - Duration::from_secs(60);
    let mut allowed_cache: HashSet<u32> = HashSet::new();

    loop {
        // Baca ulang konfigurasi bila berubah (dicek tiap 3 detik).
        if last_cfg_check.elapsed() >= Duration::from_secs(3) {
            last_cfg_check = Instant::now();
            let m = Config::modified_time();
            if m != cfg_mtime || cfg.is_none() {
                cfg_mtime = m;
                // Jika file rusak, tetap pakai konfigurasi lama.
                if let Ok(c) = Config::load() {
                    cfg = Some(c);
                    allowed_cache.clear();
                    last_policy = Instant::now() - Duration::from_secs(60);
                }
            }
        }

        let Some(c) = cfg.clone() else {
            std::thread::sleep(Duration::from_secs(5));
            continue;
        };

        if !c.enabled || elevated || c.is_exempt_user(&user) {
            if last_policy.elapsed() >= Duration::from_secs(10) {
                policy::clear_user_policies();
                last_policy = Instant::now();
            }
            std::thread::sleep(Duration::from_secs(5));
            continue;
        }

        if last_policy.elapsed() >= Duration::from_secs(10) {
            policy::apply_user_policies(&c);
            last_policy = Instant::now();
        }

        // Jika service SYSTEM berjalan, pemblokiran program (dan log) ditangani service.
        // Agen hanya memblokir sendiri sebagai cadangan bila service tidak ada.
        if !procs::named_mutex_exists(SERVICE_MUTEX) {
            enforce_processes(&c, my_pid, my_session, &mut allowed_cache);
        }
        enforce_explorer_windows(&c);

        std::thread::sleep(Duration::from_millis(c.check_interval_ms.clamp(100, 5000)));
    }
}

fn enforce_processes(cfg: &Config, my_pid: u32, my_session: u32, cache: &mut HashSet<u32>) {
    let list = procs::snapshot();
    let names: HashMap<u32, &str> = list.iter().map(|p| (p.pid, p.name.as_str())).collect();
    cache.retain(|pid| names.contains_key(pid));

    for p in &list {
        if p.pid <= 4 || p.pid == my_pid || cache.contains(&p.pid) {
            continue;
        }
        if procs::session_of(p.pid) != Some(my_session) {
            continue;
        }
        let parent = names.get(&p.ppid).copied().unwrap_or("");
        let path = procs::image_path(p.pid);
        if path.is_none() && !cfg.is_blocked_name(&p.name) {
            // Tidak bisa dibaca (proses milik sistem/admin): biarkan.
            cache.insert(p.pid);
            continue;
        }
        match cfg.block_reason(&p.name, parent, path.as_deref()) {
            None => {
                cache.insert(p.pid);
            }
            Some(r) => {
                if procs::kill(p.pid) && cfg.show_notification {
                    notify(&p.name, &format!("{r}\n\n{}", path.unwrap_or_default()));
                }
            }
        }
    }
}

fn notify(name: &str, reason: &str) {
    if NOTICE_OPEN.swap(true, Ordering::SeqCst) {
        return; // satu pesan saja dalam satu waktu
    }
    let text = wide(&format!("\"{name}\" diblokir oleh LabLock.\n\n{reason}"));
    std::thread::spawn(move || {
        let title = wide("LabLock - Komputer Laboratorium");
        unsafe {
            MessageBoxW(
                None,
                PCWSTR(text.as_ptr()),
                PCWSTR(title.as_ptr()),
                MB_OK | MB_ICONWARNING | MB_TOPMOST | MB_SETFOREGROUND,
            );
        }
        NOTICE_OPEN.store(false, Ordering::SeqCst);
    });
}

/// Setiap jendela File Explorer yang membuka lokasi di luar folder proyek
/// dialihkan kembali ke folder proyek.
fn enforce_explorer_windows(cfg: &Config) {
    unsafe {
        let Ok(windows) = CoCreateInstance::<_, IShellWindows>(&ShellWindows, None, CLSCTX_ALL) else {
            return;
        };
        let count = windows.Count().unwrap_or(0);
        for i in 0..count {
            let Ok(disp) = windows.Item(&VARIANT::from(i)) else { continue };
            let Ok(browser) = disp.cast::<IWebBrowser2>() else { continue };
            let url = browser.LocationURL().map(|b| b.to_string()).unwrap_or_default();
            let inside = file_url_to_path(&url)
                .map(|p| is_inside(&p, &cfg.project_folder))
                .unwrap_or(false);
            if inside {
                continue;
            }
            let target = VARIANT::from(BSTR::from(cfg.project_folder.as_str()));
            if browser
                .Navigate2(&target, None, None, None, None)
                .is_err()
            {
                let _ = browser.Quit();
            }
        }
    }
}
