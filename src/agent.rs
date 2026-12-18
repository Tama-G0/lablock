//! Agen yang berjalan di sesi setiap pengguna dan menegakkan aturan.
use crate::config::Config;
use crate::policy;
use crate::util::{current_user, file_url_to_path, is_elevated, is_inside, wide};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::core::{Interface, BSTR, PCWSTR, PWSTR, VARIANT};
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, TerminateProcess,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
};
use windows::Win32::UI::Shell::{IShellWindows, IWebBrowser2, ShellWindows};
use windows::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_TOPMOST,
};

static NOTICE_OPEN: AtomicBool = AtomicBool::new(false);

struct Proc {
    pid: u32,
    ppid: u32,
    name: String,
}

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
    let mut my_session = 0u32;
    unsafe {
        let _ = ProcessIdToSessionId(my_pid, &mut my_session);
    }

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

        enforce_processes(&c, my_pid, my_session, &mut allowed_cache);
        enforce_explorer_windows(&c);

        std::thread::sleep(Duration::from_millis(c.check_interval_ms.clamp(100, 5000)));
    }
}

fn snapshot() -> Vec<Proc> {
    let mut out = vec![];
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return out;
        };
        let mut e = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut e).is_ok() {
            loop {
                let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                out.push(Proc {
                    pid: e.th32ProcessID,
                    ppid: e.th32ParentProcessID,
                    name: String::from_utf16_lossy(&e.szExeFile[..len]).to_lowercase(),
                });
                if Process32NextW(snap, &mut e).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    out
}

fn enforce_processes(cfg: &Config, my_pid: u32, my_session: u32, cache: &mut HashSet<u32>) {
    let procs = snapshot();
    let names: HashMap<u32, &str> = procs.iter().map(|p| (p.pid, p.name.as_str())).collect();
    cache.retain(|pid| names.contains_key(pid));

    for p in &procs {
        if p.pid <= 4 || p.pid == my_pid || cache.contains(&p.pid) {
            continue;
        }
        let mut sess = u32::MAX;
        unsafe {
            if ProcessIdToSessionId(p.pid, &mut sess).is_err() || sess != my_session {
                continue;
            }
        }

        let parent = names.get(&p.ppid).copied().unwrap_or("");
        let reason = if cfg.is_blocked_name(&p.name) {
            Some("Program ini tidak diizinkan di laboratorium.".to_string())
        } else if cfg.is_blocked_from_shell(&p.name) && parent == "explorer.exe" {
            Some("Program ini tidak boleh dibuka langsung.".to_string())
        } else {
            match image_path(p.pid) {
                None => {
                    // Tidak bisa dibaca (proses milik sistem/admin): biarkan.
                    cache.insert(p.pid);
                    None
                }
                Some(path) if cfg.is_program_allowed(&path) => {
                    cache.insert(p.pid);
                    None
                }
                Some(path) => Some(format!(
                    "Hanya aplikasi yang sudah diinstal admin yang boleh dijalankan.\n\n{path}"
                )),
            }
        };

        if let Some(r) = reason {
            if kill(p.pid) && cfg.show_notification {
                notify(&p.name, &r);
            }
        }
    }
}

fn image_path(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(h);
        r.ok()?;
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

fn kill(pid: u32) -> bool {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) else {
            return false;
        };
        let ok = TerminateProcess(h, 1).is_ok();
        let _ = CloseHandle(h);
        ok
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
