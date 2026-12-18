//! lablock-service.exe: Windows Service yang berjalan sebagai SYSTEM.
//!
//! - Memblokir program terlarang di SEMUA sesi pengguna (tidak bisa ditutup mahasiswa).
//! - Mencatat setiap pemblokiran ke log aktivitas.
//! - Menjalankan ulang lablock-agent.exe di setiap sesi bila ditutup.
use crate::activity_log::{self, Entry};
use crate::config::{Config, INSTALL_DIR, SERVICE_MUTEX, SERVICE_NAME};
use crate::procs;
use crate::session::{self, Identity};
use crate::unlock;
use crate::util::wide;
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
use windows::Win32::System::RemoteDesktop::{
    WTSActive, WTSEnumerateSessionsW, WTSFreeMemory, WTSQueryUserToken, WTSSendMessageW,
    WTS_CURRENT_SERVER_HANDLE, WTS_SESSION_INFOW,
};
use windows::Win32::System::Threading::{
    CreateMutexW, CreateProcessAsUserW, CREATE_UNICODE_ENVIRONMENT, PROCESS_INFORMATION, STARTUPINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MB_OK, MESSAGEBOX_RESULT};
use windows_service::service::{
    ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus, ServiceType,
};
use windows_service::service_control_handler::{self, ServiceControlHandlerResult};
use windows_service::{define_windows_service, service_dispatcher};

define_windows_service!(ffi_service_main, service_main);

/// Dipanggil dari main() lablock-service.exe.
pub fn run_dispatcher() -> windows_service::Result<()> {
    service_dispatcher::start(SERVICE_NAME, ffi_service_main)
}

fn service_main(_args: Vec<OsString>) {
    let _ = run_service();
}

fn status(state: ServiceState) -> ServiceStatus {
    ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: state,
        controls_accepted: if state == ServiceState::Running {
            ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN
        } else {
            ServiceControlAccept::empty()
        },
        exit_code: ServiceExitCode::Win32(0),
        checkpoint: 0,
        wait_hint: Duration::from_secs(5),
        process_id: None,
    }
}

fn run_service() -> windows_service::Result<()> {
    let (tx, rx) = mpsc::channel::<()>();
    let handler = move |ev| match ev {
        ServiceControl::Stop | ServiceControl::Shutdown => {
            let _ = tx.send(());
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    };
    let h = service_control_handler::register(SERVICE_NAME, handler)?;
    h.set_service_status(status(ServiceState::Running))?;
    Worker::new().run(rx);
    h.set_service_status(status(ServiceState::Stopped))?;
    Ok(())
}

#[derive(Default)]
struct SessionState {
    sid: String,
    user: String,
    identity: Option<Identity>,
    unlocked_until: Option<u64>,
    mutex: Option<HANDLE>,
}

struct Worker {
    sessions: HashMap<u32, SessionState>,
    unlock_key: Option<String>,
    last_key_read: Instant,
    cfg: Option<Config>,
    cfg_mtime: Option<std::time::SystemTime>,
    last_cfg_check: Instant,
    last_agent_check: Instant,
    allowed: HashSet<u32>,
    agent_launch: HashMap<u32, Instant>,
    last_notice: HashMap<u32, Instant>,
    last_logged: HashMap<(String, String), Instant>,
    computer: String,
}

impl Worker {
    fn new() -> Self {
        let old = Instant::now() - Duration::from_secs(3600);
        Worker {
            sessions: HashMap::new(),
            unlock_key: None,
            last_key_read: old,
            cfg: None,
            cfg_mtime: None,
            last_cfg_check: old,
            last_agent_check: old,
            allowed: HashSet::new(),
            agent_launch: HashMap::new(),
            last_notice: HashMap::new(),
            last_logged: HashMap::new(),
            computer: std::env::var("COMPUTERNAME").unwrap_or_default(),
        }
    }

    fn run(mut self, stop: mpsc::Receiver<()>) {
        // Tanda bahwa service berjalan (agen lalu tidak perlu memblokir proses sendiri).
        let name = wide(SERVICE_MUTEX);
        let _mutex = unsafe { CreateMutexW(None, false, PCWSTR(name.as_ptr())) };

        loop {
            self.reload_config();
            if self.last_agent_check.elapsed() >= Duration::from_secs(2) {
                self.last_agent_check = Instant::now();
                self.ensure_agents();
                self.refresh_sessions();
            }
            let interval = match self.cfg.clone() {
                Some(c) if c.enabled => {
                    self.enforce(&c);
                    c.check_interval_ms.clamp(100, 5000)
                }
                _ => 2000,
            };
            if stop.recv_timeout(Duration::from_millis(interval)) != Err(mpsc::RecvTimeoutError::Timeout) {
                break;
            }
        }
        if let Ok(h) = _mutex {
            unsafe {
                let _ = CloseHandle(h);
            }
        }
    }

    fn reload_config(&mut self) {
        if self.last_cfg_check.elapsed() < Duration::from_secs(3) {
            return;
        }
        self.last_cfg_check = Instant::now();
        let m = Config::modified_time();
        if m != self.cfg_mtime || self.cfg.is_none() {
            self.cfg_mtime = m;
            if let Ok(c) = Config::load() {
                self.cfg = Some(c);
                self.allowed.clear();
            }
        }
    }

    fn enforce(&mut self, cfg: &Config) {
        let list = procs::snapshot();
        let names: HashMap<u32, &str> = list.iter().map(|p| (p.pid, p.name.as_str())).collect();
        self.allowed.retain(|pid| names.contains_key(pid));

        for p in &list {
            if p.pid <= 4 || self.allowed.contains(&p.pid) {
                continue;
            }
            let Some(session) = procs::session_of(p.pid) else { continue };
            if session == 0 {
                self.allowed.insert(p.pid);
                continue;
            }
            if self.sessions.get(&session).map(|s| s.unlocked_until.is_some()).unwrap_or(false) {
                continue; // dibuka sementara oleh dosen
            }
            let Some(owner) = procs::owner(p.pid) else {
                continue;
            };
            if owner.is_service_account || owner.elevated || cfg.is_exempt_user(&owner.user) {
                self.allowed.insert(p.pid);
                continue;
            }
            let parent = names.get(&p.ppid).copied().unwrap_or("");
            let path = procs::image_path(p.pid);
            let Some(reason) = cfg.block_reason(&p.name, parent, path.as_deref()) else {
                if path.is_some() {
                    self.allowed.insert(p.pid);
                }
                continue;
            };
            if procs::kill(p.pid) {
                let path = path.unwrap_or_default();
                let student = self.student_label(session);
                self.log(&owner.user, &p.name, &path, &reason, &student);
                if cfg.show_notification {
                    self.notify(session, &p.name, &reason, &path);
                }
            }
        }
    }

    fn student_label(&self, session: u32) -> String {
        self.sessions
            .get(&session)
            .and_then(|s| s.identity.as_ref())
            .map(|i| i.label())
            .unwrap_or_default()
    }

    fn log(&mut self, user: &str, program: &str, path: &str, reason: &str, student: &str) {
        // Hindari banjir log bila program yang sama dicoba berulang-ulang.
        let key = (user.to_lowercase(), path.to_lowercase());
        if let Some(t) = self.last_logged.get(&key) {
            if t.elapsed() < Duration::from_secs(10) {
                return;
            }
        }
        self.last_logged.insert(key, Instant::now());
        if self.last_logged.len() > 500 {
            self.last_logged.retain(|_, t| t.elapsed() < Duration::from_secs(10));
        }
        let _ = activity_log::append(&Entry {
            time: activity_log::now_string(),
            computer: self.computer.clone(),
            user: user.into(),
            program: program.into(),
            path: path.into(),
            reason: reason.into(),
            student: student.into(),
        });
    }

    fn log_event(&mut self, user: &str, what: &str, student: &str) {
        let _ = activity_log::append(&Entry {
            time: activity_log::now_string(),
            computer: self.computer.clone(),
            user: user.into(),
            program: "-".into(),
            path: "-".into(),
            reason: what.into(),
            student: student.into(),
        });
    }

    /// Perbarui data tiap sesi: akun, identitas mahasiswa (NIM), dan buka-kunci sementara.
    fn refresh_sessions(&mut self) {
        if self.last_key_read.elapsed() >= Duration::from_secs(5) {
            self.last_key_read = Instant::now();
            self.unlock_key = std::fs::read_to_string(crate::config::UNLOCK_KEY_PATH)
                .ok()
                .map(|k| k.trim().to_string())
                .filter(|k| !k.is_empty());
        }
        let active = active_sessions();
        // Sesi yang sudah logoff.
        let gone: Vec<u32> = self.sessions.keys().filter(|s| !active.contains(s)).copied().collect();
        for s in gone {
            if let Some(st) = self.sessions.remove(&s) {
                if let Some(h) = st.mutex {
                    unsafe {
                        let _ = CloseHandle(h);
                    }
                }
            }
        }

        let list = procs::snapshot();
        for sess in active {
            // Cari pemilik sesi dari explorer.exe / lablock-agent.exe.
            let owner = list
                .iter()
                .filter(|p| p.name == "explorer.exe" || p.name == "lablock-agent.exe")
                .filter(|p| procs::session_of(p.pid) == Some(sess))
                .find_map(|p| procs::owner(p.pid).filter(|o| !o.is_service_account));
            let Some(owner) = owner else { continue };

            let identity = session::identity_of(&owner.sid, sess);
            let logon = session::logon_time(sess);
            let unlocked_until = match (&self.unlock_key, session::unlock_request_of(&owner.sid)) {
                (Some(key), Some((until, tok))) if unlock::verify(key, sess, logon, until, &tok) => Some(until),
                _ => None,
            };

            let st = self.sessions.entry(sess).or_default();
            let user_changed = st.sid != owner.sid;
            st.sid = owner.sid.clone();
            st.user = owner.user.clone();
            let new_login = identity.is_some() && (user_changed || st.identity != identity);
            st.identity = identity.clone();

            let was_unlocked = st.unlocked_until;
            st.unlocked_until = unlocked_until;
            match (unlocked_until.is_some(), st.mutex) {
                (true, None) => {
                    let name = wide(&session::unlock_mutex_name(sess));
                    st.mutex = unsafe { CreateMutexW(None, false, PCWSTR(name.as_ptr())).ok() };
                }
                (false, Some(h)) => {
                    unsafe {
                        let _ = CloseHandle(h);
                    }
                    st.mutex = None;
                }
                _ => {}
            }

            let label = identity.as_ref().map(|i| i.label()).unwrap_or_default();
            if new_login {
                self.log_event(&owner.user, "Login mahasiswa", &label);
            }
            match (was_unlocked, unlocked_until) {
                (None, Some(u)) => {
                    let mins = u.saturating_sub(unlock::now_unix()).div_ceil(60);
                    self.log_event(&owner.user, &format!("Dibuka sementara oleh dosen ({mins} menit)"), &label);
                }
                (Some(_), None) => {
                    // Kunci aktif lagi: periksa ulang semua program di sesi ini.
                    self.allowed.clear();
                    self.log_event(&owner.user, "Dikunci kembali", &label);
                }
                _ => {}
            }
        }
    }

    fn notify(&mut self, session: u32, program: &str, reason: &str, path: &str) {
        if let Some(t) = self.last_notice.get(&session) {
            if t.elapsed() < Duration::from_secs(3) {
                return;
            }
        }
        self.last_notice.insert(session, Instant::now());
        let lab = self.cfg.as_ref().map(|c| c.lab_name.clone()).unwrap_or_default();
        let title: Vec<u16> = format!("LabLock - {lab}").encode_utf16().collect();
        let mut text = format!("\"{program}\" diblokir oleh LabLock.\n\n{reason}");
        if !path.is_empty() {
            text.push_str(&format!("\n\n{path}"));
        }
        let msg: Vec<u16> = text.encode_utf16().collect();
        let mut resp = MESSAGEBOX_RESULT::default();
        unsafe {
            let _ = WTSSendMessageW(
                WTS_CURRENT_SERVER_HANDLE,
                session,
                PCWSTR(title.as_ptr()),
                (title.len() * 2) as u32,
                PCWSTR(msg.as_ptr()),
                (msg.len() * 2) as u32,
                MB_OK | MB_ICONWARNING,
                15,
                &mut resp,
                false,
            );
        }
    }

    /// Pastikan lablock-agent.exe berjalan di setiap sesi yang sedang login.
    fn ensure_agents(&mut self) {
        let sessions = active_sessions();
        self.agent_launch.retain(|s, _| sessions.contains(s));
        let list = procs::snapshot();
        let running: HashSet<u32> = list
            .iter()
            .filter(|p| p.name == "lablock-agent.exe")
            .filter_map(|p| procs::session_of(p.pid))
            .collect();
        for s in sessions {
            if running.contains(&s) {
                continue;
            }
            if let Some(t) = self.agent_launch.get(&s) {
                if t.elapsed() < Duration::from_secs(5) {
                    continue;
                }
            }
            self.agent_launch.insert(s, Instant::now());
            let _ = launch_agent(s);
        }
    }
}

fn active_sessions() -> Vec<u32> {
    let mut out = vec![];
    unsafe {
        let mut info: *mut WTS_SESSION_INFOW = std::ptr::null_mut();
        let mut count = 0u32;
        if WTSEnumerateSessionsW(WTS_CURRENT_SERVER_HANDLE, 0, 1, &mut info, &mut count).is_ok() {
            for i in 0..count as usize {
                let s = &*info.add(i);
                if s.State == WTSActive && s.SessionId != 0 {
                    out.push(s.SessionId);
                }
            }
            WTSFreeMemory(info as _);
        }
    }
    out
}

fn launch_agent(session: u32) -> windows::core::Result<()> {
    unsafe {
        let mut token = HANDLE::default();
        WTSQueryUserToken(session, &mut token)?;
        let mut env: *mut core::ffi::c_void = std::ptr::null_mut();
        let env_ok = CreateEnvironmentBlock(&mut env, token, false).is_ok();

        let mut desktop = wide("winsta0\\default");
        let si = STARTUPINFOW {
            cb: std::mem::size_of::<STARTUPINFOW>() as u32,
            lpDesktop: PWSTR(desktop.as_mut_ptr()),
            ..Default::default()
        };
        let mut pi = PROCESS_INFORMATION::default();
        let mut cmd = wide(&format!("\"{INSTALL_DIR}\\lablock-agent.exe\""));
        let r = CreateProcessAsUserW(
            token,
            PCWSTR::null(),
            PWSTR(cmd.as_mut_ptr()),
            None,
            None,
            false,
            CREATE_UNICODE_ENVIRONMENT,
            if env_ok { Some(env) } else { None },
            PCWSTR::null(),
            &si,
            &mut pi,
        );
        if env_ok {
            let _ = DestroyEnvironmentBlock(env);
        }
        let _ = CloseHandle(token);
        if r.is_ok() {
            let _ = CloseHandle(pi.hProcess);
            let _ = CloseHandle(pi.hThread);
        }
        r
    }
}

// ---------------------------------------------------------------- kontrol service (admin)

pub mod control {
    use super::*;
    use std::path::PathBuf;
    use windows_service::service::{
        ServiceAccess, ServiceAction, ServiceActionType, ServiceErrorControl, ServiceFailureActions,
        ServiceFailureResetPeriod, ServiceInfo, ServiceStartType,
    };
    use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

    fn manager(create: bool) -> windows_service::Result<ServiceManager> {
        let mut access = ServiceManagerAccess::CONNECT;
        if create {
            access |= ServiceManagerAccess::CREATE_SERVICE;
        }
        ServiceManager::local_computer(None::<&str>, access)
    }

    /// Some(true) = berjalan, Some(false) = terpasang tapi berhenti, None = belum terpasang.
    pub fn is_running() -> Option<bool> {
        let svc = manager(false).ok()?.open_service(SERVICE_NAME, ServiceAccess::QUERY_STATUS).ok()?;
        Some(svc.query_status().ok()?.current_state == ServiceState::Running)
    }

    /// Hentikan service (jika ada) dan tunggu sampai benar-benar berhenti.
    pub fn stop() {
        let Ok(m) = manager(false) else { return };
        let Ok(svc) = m.open_service(SERVICE_NAME, ServiceAccess::STOP | ServiceAccess::QUERY_STATUS) else {
            return;
        };
        let _ = svc.stop();
        for _ in 0..50 {
            match svc.query_status() {
                Ok(s) if s.current_state != ServiceState::Stopped => std::thread::sleep(Duration::from_millis(200)),
                _ => break,
            }
        }
    }

    /// Pasang (atau perbarui) service lalu jalankan.
    pub fn install_and_start() -> Result<(), String> {
        let m = manager(true).map_err(|e| format!("Service Manager: {e}"))?;
        let info = ServiceInfo {
            name: SERVICE_NAME.into(),
            display_name: "LabLock - Pengunci Komputer Lab".into(),
            service_type: ServiceType::OWN_PROCESS,
            start_type: ServiceStartType::AutoStart,
            error_control: ServiceErrorControl::Normal,
            executable_path: PathBuf::from(INSTALL_DIR).join("lablock-service.exe"),
            launch_arguments: vec![],
            dependencies: vec![],
            account_name: None, // LocalSystem
            account_password: None,
        };
        let access = ServiceAccess::QUERY_STATUS
            | ServiceAccess::START
            | ServiceAccess::STOP
            | ServiceAccess::CHANGE_CONFIG;
        let svc = match m.open_service(SERVICE_NAME, access) {
            Ok(s) => {
                s.change_config(&info).map_err(|e| format!("ubah service: {e}"))?;
                s
            }
            Err(_) => m.create_service(&info, access).map_err(|e| format!("buat service: {e}"))?,
        };
        let _ = svc.set_description("Memblokir instalasi dan aplikasi tidak resmi di komputer laboratorium.");
        let restart = ServiceAction { action_type: ServiceActionType::Restart, delay: Duration::from_secs(2) };
        let _ = svc.update_failure_actions(ServiceFailureActions {
            reset_period: ServiceFailureResetPeriod::After(Duration::from_secs(86400)),
            reboot_msg: None,
            command: None,
            actions: Some(vec![restart.clone(), restart.clone(), restart]),
        });
        if !matches!(svc.query_status().map(|s| s.current_state), Ok(ServiceState::Running)) {
            svc.start::<&str>(&[]).map_err(|e| format!("jalankan service: {e}"))?;
        }
        Ok(())
    }

    pub fn uninstall() {
        stop();
        if let Ok(m) = manager(false) {
            if let Ok(svc) = m.open_service(SERVICE_NAME, ServiceAccess::DELETE) {
                let _ = svc.delete();
            }
        }
    }
}
