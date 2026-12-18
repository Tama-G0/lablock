//! Data per sesi login: identitas mahasiswa (NIM) dan status buka-kunci.
//! Disimpan di HKCU\Software\LabLock\Session milik akun yang login, dan
//! diikat ke waktu login sesi agar data login sebelumnya tidak terpakai lagi.
use crate::procs;
use winreg::enums::*;
use winreg::RegKey;
use windows::Win32::System::RemoteDesktop::{
    WTSFreeMemory, WTSQuerySessionInformationW, WTSSessionInfo, WTSINFOW, WTS_CURRENT_SERVER_HANDLE,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::core::PWSTR;

pub const SESSION_KEY: &str = r"Software\LabLock\Session";

#[derive(Clone, Debug, PartialEq)]
pub struct Identity {
    pub nim: String,
    pub name: String,
}

impl Identity {
    pub fn label(&self) -> String {
        format!("{} - {}", self.nim, self.name)
    }
}

pub fn current_session() -> u32 {
    procs::session_of(unsafe { GetCurrentProcessId() }).unwrap_or(0)
}

/// Waktu login sesi (format FILETIME). 0 jika tidak diketahui.
pub fn logon_time(session: u32) -> i64 {
    unsafe {
        let mut buf = PWSTR::null();
        let mut len = 0u32;
        if WTSQuerySessionInformationW(WTS_CURRENT_SERVER_HANDLE, session, WTSSessionInfo, &mut buf, &mut len).is_err() {
            return 0;
        }
        let info = &*(buf.0 as *const WTSINFOW);
        let t = info.LogonTime;
        WTSFreeMemory(buf.0 as _);
        t
    }
}

pub fn unlock_mutex_name(session: u32) -> String {
    format!("Global\\LabLockUnlock_{session}")
}

/// Apakah sesi ini sedang dibuka kuncinya (sudah diverifikasi service)?
pub fn is_unlocked(session: u32) -> bool {
    procs::named_mutex_exists(&unlock_mutex_name(session))
}

fn get(k: &RegKey, name: &str) -> String {
    k.get_value::<String, _>(name).unwrap_or_default()
}

fn read_identity_from(k: &RegKey, session: u32) -> Option<Identity> {
    let logon: i64 = get(k, "Logon").parse().ok()?;
    if logon != logon_time(session) {
        return None; // data dari login sebelumnya
    }
    let nim = get(k, "Nim");
    if nim.is_empty() {
        return None;
    }
    Some(Identity { nim, name: get(k, "Nama") })
}

/// Identitas mahasiswa di sesi ini (dibaca oleh agen / jendela di akun itu).
pub fn my_identity() -> Option<Identity> {
    let k = RegKey::predef(HKEY_CURRENT_USER).open_subkey(SESSION_KEY).ok()?;
    read_identity_from(&k, current_session())
}

pub fn write_my_identity(nim: &str, name: &str) -> std::io::Result<()> {
    let (k, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(SESSION_KEY)?;
    k.set_value("Logon", &logon_time(current_session()).to_string())?;
    k.set_value("Nama", &name.trim().to_string())?;
    k.set_value("Nim", &nim.trim().to_string())
}

fn user_key(sid: &str) -> Option<RegKey> {
    RegKey::predef(HKEY_USERS).open_subkey(format!(r"{sid}\{SESSION_KEY}")).ok()
}

/// Identitas mahasiswa pada sesi lain (dibaca oleh service lewat HKEY_USERS\<SID>).
pub fn identity_of(sid: &str, session: u32) -> Option<Identity> {
    read_identity_from(&user_key(sid)?, session)
}

/// Tulis permintaan buka-kunci (token dihitung dari password) di sesi ini.
pub fn write_my_unlock(until: u64, token: &str) -> std::io::Result<()> {
    let (k, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(SESSION_KEY)?;
    k.set_value("UnlockUntil", &until.to_string())?;
    k.set_value("UnlockToken", &token.to_string())
}

pub fn clear_my_unlock() {
    if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(SESSION_KEY, KEY_SET_VALUE) {
        let _ = k.delete_value("UnlockUntil");
        let _ = k.delete_value("UnlockToken");
    }
}

/// (sampai, token) permintaan buka-kunci pada sesi lain.
pub fn unlock_request_of(sid: &str) -> Option<(u64, String)> {
    let k = user_key(sid)?;
    let until = get(&k, "UnlockUntil").parse().ok()?;
    let tok = get(&k, "UnlockToken");
    if tok.is_empty() { None } else { Some((until, tok)) }
}

/// Batas waktu buka-kunci di sesi ini (detik Unix), jika ada.
pub fn my_unlock_until() -> Option<u64> {
    let k = RegKey::predef(HKEY_CURRENT_USER).open_subkey(SESSION_KEY).ok()?;
    get(&k, "UnlockUntil").parse().ok()
}
