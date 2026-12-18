//! Log aktivitas: setiap program yang diblokir dicatat ke
//! C:\ProgramData\LabLock\logs\AAAA-BB.csv (satu file per bulan, pemisah ';').
use crate::config::LOG_DIR;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub time: String,
    pub computer: String,
    pub user: String,
    pub program: String,
    pub path: String,
    pub reason: String,
    /// "NIM - Nama" mahasiswa yang login (kosong jika tidak ada).
    pub student: String,
}

pub const HEADER: &str = "Waktu;Komputer;Akun;Program;Lokasi;Alasan;Mahasiswa";

fn clean(s: &str) -> String {
    s.replace([';', '\r', '\n'], " ")
}

impl Entry {
    pub fn to_line(&self) -> String {
        [&self.time, &self.computer, &self.user, &self.program, &self.path, &self.reason, &self.student]
            .iter()
            .map(|s| clean(s))
            .collect::<Vec<_>>()
            .join(";")
    }

    pub fn parse(line: &str) -> Option<Entry> {
        let f: Vec<&str> = line.split(';').collect();
        if f.len() < 6 || f[0] == "Waktu" || line.starts_with("sep=") {
            return None;
        }
        Some(Entry {
            time: f[0].into(),
            computer: f[1].into(),
            user: f[2].into(),
            program: f[3].into(),
            path: f[4].into(),
            reason: f[5].into(),
            student: f.get(6).map(|s| s.to_string()).unwrap_or_default(),
        })
    }

    pub fn matches(&self, filter: &str) -> bool {
        let f = filter.trim().to_lowercase();
        f.is_empty() || self.to_line().to_lowercase().contains(&f)
    }
}

/// Waktu lokal "AAAA-BB-HH JJ:MM:DD".
#[cfg(windows)]
pub fn now_string() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}

/// Tanggal & jam lokal dalam Bahasa Indonesia, misal "Jumat, 18 Desember 2026 · 17:50".
#[cfg(windows)]
pub fn pretty_now() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    const HARI: [&str; 7] = ["Minggu", "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu"];
    const BULAN: [&str; 12] = [
        "Januari", "Februari", "Maret", "April", "Mei", "Juni", "Juli", "Agustus", "September",
        "Oktober", "November", "Desember",
    ];
    format!(
        "{}, {} {} {} · {:02}:{:02}",
        HARI[(t.wDayOfWeek as usize) % 7],
        t.wDay,
        BULAN[(t.wMonth as usize).clamp(1, 12) - 1],
        t.wYear,
        t.wHour,
        t.wMinute
    )
}

/// Tambahkan satu entri ke file log bulan ini.
#[cfg(windows)]
pub fn append(e: &Entry) -> std::io::Result<()> {
    use std::io::Write;
    std::fs::create_dir_all(LOG_DIR)?;
    let month = &e.time[..7.min(e.time.len())];
    let path = format!(r"{LOG_DIR}\{month}.csv");
    let new = !std::path::Path::new(&path).exists();
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&path)?;
    if new {
        // "sep=;" agar Excel langsung memisahkan kolom dengan benar.
        writeln!(f, "sep=;\r\n{HEADER}\r")?;
    }
    writeln!(f, "{}\r", e.to_line())
}

/// Baca entri terbaru (paling baru di depan), maksimal `limit`.
pub fn read_recent(limit: usize) -> Vec<Entry> {
    read_recent_from(LOG_DIR, limit)
}

pub fn read_recent_from(dir: &str, limit: usize) -> Vec<Entry> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().map(|x| x == "csv").unwrap_or(false))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files.reverse();
    let mut out = vec![];
    for f in files {
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        let mut entries: Vec<Entry> = text.lines().filter_map(|l| Entry::parse(l.trim_end())).collect();
        entries.reverse();
        out.extend(entries);
        if out.len() >= limit {
            out.truncate(limit);
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let e = Entry {
            time: "2026-12-18 10:00:00".into(),
            computer: "LAB-01".into(),
            user: "mhs01".into(),
            program: "setup.exe".into(),
            path: r"C:\Users\mhs01\Downloads\setup;x.exe".into(),
            reason: "Hanya aplikasi...".into(),
            student: "2201001 - Budi".into(),
        };
        let line = e.to_line();
        let back = Entry::parse(&line).unwrap();
        assert_eq!(back.path, r"C:\Users\mhs01\Downloads\setup x.exe");
        assert!(Entry::parse(HEADER).is_none());
        assert!(Entry::parse("sep=;").is_none());
        assert!(back.matches("MHS01"));
        assert_eq!(back.student, "2201001 - Budi");
        // Format lama (6 kolom) tetap terbaca.
        assert_eq!(Entry::parse("a;b;c;d;e;f").unwrap().student, "");

        let dir = std::env::temp_dir().join("lablock_log_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("2026-11.csv"), format!("sep=;\n{HEADER}\n{}\n", line.replace("12-18", "11-01"))).unwrap();
        std::fs::write(dir.join("2026-12.csv"), format!("sep=;\n{HEADER}\n{line}\n{}\n", line.replace("10:00", "11:00"))).unwrap();
        let r = read_recent_from(dir.to_str().unwrap(), 2);
        assert_eq!(r.len(), 2);
        assert!(r[0].time.contains("11:00"));
        assert_eq!(read_recent_from(dir.to_str().unwrap(), 10).len(), 3);
    }
}
