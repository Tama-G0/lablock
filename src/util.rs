
/// Ubah string menjadi UTF-16 berakhiran nol untuk API Win32.
#[cfg(windows)]
pub fn wide(s: &str) -> Vec<u16> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

/// Normalisasi path untuk perbandingan: huruf kecil, pakai '\', tanpa awalan \\?\, diakhiri '\'.
pub fn norm_dir(p: &str) -> String {
    let mut s = norm_path(p);
    if !s.ends_with('\\') {
        s.push('\\');
    }
    s
}

pub fn norm_path(p: &str) -> String {
    let mut s = p.trim().replace('/', "\\").to_lowercase();
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        s = rest.to_string();
    }
    s
}

/// Apakah `path` berada di dalam (atau sama dengan) folder `dir`?
/// `*` di `dir` cocok dengan satu nama folder apa saja, misal `C:\Users\*\AppData\`.
pub fn is_inside(path: &str, dir: &str) -> bool {
    if dir.contains('*') {
        let d = norm_path(dir);
        let p = norm_path(path);
        let ds: Vec<&str> = d.trim_end_matches('\\').split('\\').collect();
        let ps: Vec<&str> = p.split('\\').collect();
        return ps.len() >= ds.len() && ds.iter().zip(&ps).all(|(a, b)| *a == "*" || a == b);
    }
    let d = norm_dir(dir);
    let p = norm_path(path);
    p == d.trim_end_matches('\\') || p.starts_with(&d)
}

/// Nama pengguna yang sedang login (sesi ini).
pub fn current_user() -> String {
    std::env::var("USERNAME").unwrap_or_default()
}

/// Apakah proses ini berjalan dengan hak administrator (elevated)?
#[cfg(windows)]
pub fn is_elevated() -> bool {
    unsafe { windows::Win32::UI::Shell::IsUserAnAdmin().as_bool() }
}

/// Jalankan perintah tanpa menampilkan jendela, kembalikan (sukses, output).
#[cfg(windows)]
pub fn run(cmd: &str, args: &[&str]) -> (bool, String) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    match std::process::Command::new(cmd)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        Ok(o) => {
            let mut text = String::from_utf8_lossy(&o.stdout).to_string();
            text.push_str(&String::from_utf8_lossy(&o.stderr));
            (o.status.success(), text)
        }
        Err(e) => (false, e.to_string()),
    }
}

/// Ubah URL file:/// dari File Explorer menjadi path Windows.
pub fn file_url_to_path(url: &str) -> Option<String> {
    let rest = if let Some(r) = url.strip_prefix("file:///") {
        r.to_string()
    } else if let Some(r) = url.strip_prefix("file://") {
        format!("//{r}") // UNC: file://server/share
    } else {
        return None;
    };
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&rest[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    Some(String::from_utf8_lossy(&out).replace('/', "\\"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn paths() {
        assert!(is_inside(r"D:\Proyek\a\b.txt", r"D:\Proyek"));
        assert!(is_inside(r"d:\proyek", r"D:\Proyek\"));
        assert!(!is_inside(r"D:\ProyekLain\x", r"D:\Proyek"));
        assert_eq!(file_url_to_path("file:///D:/Proyek/Tugas%201").unwrap(), r"D:\Proyek\Tugas 1");
        assert_eq!(file_url_to_path("file://server/share/x").unwrap(), r"\\server\share\x");
        assert!(file_url_to_path("").is_none());
    }

    #[test]
    fn wildcard() {
        let od = r"C:\Users\*\AppData\Local\Microsoft\OneDrive\";
        assert!(is_inside(r"C:\Users\mhs01\AppData\Local\Microsoft\OneDrive\OneDrive.exe", od));
        assert!(is_inside(r"C:\Users\mhs01\AppData\Local\Microsoft\OneDrive\24.1\x.exe", od));
        assert!(!is_inside(r"C:\Users\mhs01\Downloads\OneDrive.exe", od));
    }

    #[test]
    fn rules() {
        let c = Config::default();
        assert!(c.is_program_allowed(r"C:\Program Files\Microsoft VS Code\Code.exe"));
        assert!(c.is_program_allowed(r"C:\Windows\explorer.exe"));
        assert!(!c.is_program_allowed(r"C:\Users\mhs\Downloads\setup.exe"));
        assert!(!c.is_program_allowed(r"C:\Windows\Temp\x.exe"));
        assert!(!c.is_program_allowed(r"D:\Proyek\main.exe"));
        assert!(c.is_blocked_name("Taskmgr.exe"));
        assert!(c.is_blocked_from_shell("cmd.exe"));
        assert_eq!(c.project_drive(), Some('D'));
        assert_eq!(c.effective_project_folder(Some("2201001")), r"D:\Proyek\2201001");
        assert_eq!(c.effective_project_folder(Some("../..")), r"D:\Proyek");
        assert_eq!(c.effective_project_folder(None), r"D:\Proyek");
        assert!(c.valid_nim("2201001"));
        assert!(!c.valid_nim("12"));
        assert!(!c.valid_nim("22 01/001"));
        let parsed: Config = toml::from_str(&c.to_commented_toml()).unwrap();
        assert_eq!(parsed.denied_paths, c.denied_paths);
        assert_eq!(parsed.project_folder, c.project_folder);
    }
}
