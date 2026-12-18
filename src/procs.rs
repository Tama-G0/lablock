//! Fungsi bantu proses Windows (dipakai agen dan service).
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, ERROR_FILE_NOT_FOUND, HANDLE};
use windows::Win32::Security::{
    GetTokenInformation, LookupAccountSidW, TokenElevation, TokenUser, SID_NAME_USE,
    TOKEN_ELEVATION, TOKEN_QUERY, TOKEN_USER,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{
    OpenMutexW, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW, TerminateProcess,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, SYNCHRONIZATION_SYNCHRONIZE,
};

pub struct Proc {
    pub pid: u32,
    pub ppid: u32,
    /// Nama file .exe, huruf kecil.
    pub name: String,
}

pub fn snapshot() -> Vec<Proc> {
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

pub fn session_of(pid: u32) -> Option<u32> {
    let mut s = 0u32;
    unsafe { ProcessIdToSessionId(pid, &mut s).ok().map(|_| s) }
}

pub fn image_path(pid: u32) -> Option<String> {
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

pub fn kill(pid: u32) -> bool {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) else {
            return false;
        };
        let ok = TerminateProcess(h, 1).is_ok();
        let _ = CloseHandle(h);
        ok
    }
}

/// Pemilik proses.
pub struct Owner {
    /// Nama akun (tanpa domain).
    pub user: String,
    /// SID akun, misal S-1-5-21-...
    pub sid: String,
    /// SID akun layanan bawaan (SYSTEM, LOCAL SERVICE, NETWORK SERVICE, DWM, UMFD, dll.)
    pub is_service_account: bool,
    /// Berjalan dengan hak administrator (Run as administrator).
    pub elevated: bool,
}

pub fn owner(pid: u32) -> Option<Owner> {
    unsafe {
        let hp = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut tok = HANDLE::default();
        let r = OpenProcessToken(hp, TOKEN_QUERY, &mut tok);
        let _ = CloseHandle(hp);
        r.ok()?;

        let mut buf = vec![0u8; 256];
        let mut len = 0u32;
        let ok = GetTokenInformation(tok, TokenUser, Some(buf.as_mut_ptr() as _), buf.len() as u32, &mut len);
        if ok.is_err() {
            let _ = CloseHandle(tok);
            return None;
        }
        let tu = &*(buf.as_ptr() as *const TOKEN_USER);
        let sid = tu.User.Sid;

        let mut elev = TOKEN_ELEVATION::default();
        let mut l2 = 0u32;
        let elevated = GetTokenInformation(
            tok,
            TokenElevation,
            Some(&mut elev as *mut _ as _),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut l2,
        )
        .is_ok()
            && elev.TokenIsElevated != 0;
        let _ = CloseHandle(tok);

        let mut name = [0u16; 256];
        let mut nlen = name.len() as u32;
        let mut dom = [0u16; 256];
        let mut dlen = dom.len() as u32;
        let mut use_ = SID_NAME_USE::default();
        let user = if LookupAccountSidW(
            PCWSTR::null(),
            sid,
            PWSTR(name.as_mut_ptr()),
            &mut nlen,
            PWSTR(dom.as_mut_ptr()),
            &mut dlen,
            &mut use_,
        )
        .is_ok()
        {
            String::from_utf16_lossy(&name[..nlen as usize])
        } else {
            String::new()
        };
        let domain = String::from_utf16_lossy(&dom[..dlen as usize]).to_lowercase();

        // S-1-5-xx dengan sub-otoritas tunggal (18,19,20) = akun layanan; DWM-x / UMFD-x juga.
        let sid_str = sid_to_string(sid);
        let is_service_account = matches!(sid_str.as_str(), "S-1-5-18" | "S-1-5-19" | "S-1-5-20")
            || sid_str.starts_with("S-1-5-90-")
            || sid_str.starts_with("S-1-5-96-")
            || domain == "window manager"
            || domain == "font driver host"
            || user.is_empty();
        Some(Owner { user, sid: sid_str, is_service_account, elevated })
    }
}

unsafe fn sid_to_string(sid: windows::Win32::Security::PSID) -> String {
    use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
    let mut p = PWSTR::null();
    if ConvertSidToStringSidW(sid, &mut p).is_ok() {
        let s = p.to_string().unwrap_or_default();
        let _ = windows::Win32::Foundation::LocalFree(windows::Win32::Foundation::HLOCAL(p.0 as _));
        s
    } else {
        String::new()
    }
}

/// Apakah objek mutex bernama ada (meskipun tidak boleh dibuka)?
pub fn named_mutex_exists(name: &str) -> bool {
    let w = crate::util::wide(name);
    unsafe {
        match OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, PCWSTR(w.as_ptr())) {
            Ok(h) => {
                let _ = CloseHandle(h);
                true
            }
            Err(e) => e.code() != ERROR_FILE_NOT_FOUND.to_hresult(),
        }
    }
}
