//! Buka kunci sementara dengan password.
//!
//! - Admin mengatur password -> disimpan `key = derive_key(salt, password)` di
//!   C:\ProgramData\LabLock\secret\unlock.key (hanya admin & SYSTEM yang bisa membaca).
//! - Di PC mahasiswa, dosen menekan Ctrl+Alt+Shift+L dan mengetik password.
//!   Jendela buka-kunci menghitung `token(key, sesi, sampai)` dan menulisnya ke HKCU.
//! - Service (SYSTEM) memeriksa token dengan kunci rahasia. Mahasiswa tidak bisa
//!   membuat token sendiri tanpa password, dan token lama tidak berlaku untuk waktu/sesi lain.
use sha2::{Digest, Sha256};

const ROUNDS: u32 = 100_000;

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn new_salt() -> String {
    let mut b = [0u8; 16];
    getrandom::getrandom(&mut b).expect("random");
    hex(&b)
}

/// Kunci dari password (diulang banyak kali agar sulit ditebak).
pub fn derive_key(salt: &str, password: &str) -> String {
    let mut h = Sha256::new();
    h.update(salt.as_bytes());
    h.update(password.as_bytes());
    let mut d = h.finalize();
    for _ in 0..ROUNDS {
        let mut h = Sha256::new();
        h.update(d);
        h.update(password.as_bytes());
        d = h.finalize();
    }
    hex(&d)
}

/// Token buka-kunci untuk satu sesi login sampai waktu tertentu (detik Unix).
pub fn token(key: &str, session: u32, logon: i64, until: u64) -> String {
    let mut h = Sha256::new();
    h.update(format!("lablock-unlock:{key}:{session}:{logon}:{until}").as_bytes());
    hex(&h.finalize())
}

pub fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Apakah token sah dan belum kedaluwarsa? (maksimal 4 jam ke depan)
pub fn verify(key: &str, session: u32, logon: i64, until: u64, tok: &str) -> bool {
    let now = now_unix();
    !key.is_empty() && until > now && until <= now + 4 * 3600 && token(key, session, logon, until) == tok
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unlock_flow() {
        let salt = new_salt();
        let key = derive_key(&salt, "rahasia");
        assert_eq!(key, derive_key(&salt, "rahasia"));
        assert_ne!(key, derive_key(&salt, "salah"));
        let until = now_unix() + 900;
        let t = token(&key, 2, 123, until);
        assert!(verify(&key, 2, 123, until, &t));
        assert!(!verify(&key, 3, 123, until, &t)); // sesi lain
        assert!(!verify(&key, 2, 124, until, &t)); // login lain
        assert!(!verify(&key, 2, 123, until + 60, &t)); // waktu diubah
        assert!(!verify(&derive_key(&salt, "salah"), 2, 123, until, &t));
        let past = now_unix() - 1;
        assert!(!verify(&key, 2, 123, past, &token(&key, 2, 123, past)));
    }
}
