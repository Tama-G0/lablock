#[cfg(not(windows))]
fn main() { eprintln!("LabLock hanya untuk Windows."); }

#[cfg(windows)]
mod app {
//! lablock.exe — alat admin untuk memasang dan mengatur LabLock.
use lablock::config::{Config, CONFIG_PATH, DATA_DIR, INSTALL_DIR};
use lablock::{policy, util};
use std::path::PathBuf;

const HELP: &str = r#"LabLock - pengunci komputer laboratorium

Jalankan dari Command Prompt "Run as administrator".

PERINTAH
  lablock install [--folder D:\Proyek] [--exempt NAMA_AKUN ...]
        Pasang LabLock di komputer ini. Akun yang menjalankan perintah
        ini otomatis dikecualikan (tidak dikunci).
  lablock enable        Aktifkan penguncian.
  lablock disable       Matikan penguncian sementara (tanpa uninstall).
  lablock status        Tampilkan konfigurasi dan status.
  lablock check PATH    Cek apakah program di PATH boleh dijalankan.
  lablock uninstall     Hapus LabLock dari komputer ini.
  lablock help          Tampilkan bantuan ini.

Konfigurasi lengkap: C:\ProgramData\LabLock\config.toml
"#;

pub fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(|s| s.to_lowercase()).unwrap_or_default();
    let code = match cmd.as_str() {
        "install" => install(&args[1..]),
        "uninstall" => uninstall(),
        "enable" => set_enabled(true),
        "disable" => set_enabled(false),
        "status" => status(),
        "check" => check(&args[1..]),
        _ => {
            println!("{HELP}");
            0
        }
    };
    std::process::exit(code);
}

fn need_admin() -> bool {
    if util::is_elevated() {
        return true;
    }
    eprintln!("Perintah ini harus dijalankan sebagai administrator.");
    eprintln!("Klik kanan Command Prompt > Run as administrator, lalu ulangi.");
    false
}

fn install(args: &[String]) -> i32 {
    if !need_admin() {
        return 1;
    }
    // Pakai konfigurasi lama jika sudah pernah dipasang.
    let mut cfg = Config::load().unwrap_or_default();
    let me = util::current_user();
    if !me.is_empty() && !cfg.is_exempt_user(&me) {
        cfg.exempt_users.push(me);
    }
    let mut i = 0;
    while i < args.len() {
        match args[i].to_lowercase().as_str() {
            "--folder" if i + 1 < args.len() => {
                cfg.project_folder = args[i + 1].trim_end_matches('\\').to_string();
                i += 2;
            }
            "--exempt" if i + 1 < args.len() => {
                if !cfg.is_exempt_user(&args[i + 1]) {
                    cfg.exempt_users.push(args[i + 1].clone());
                }
                i += 2;
            }
            other => {
                eprintln!("Argumen tidak dikenal: {other}\n\n{HELP}");
                return 1;
            }
        }
    }
    cfg.enabled = true;

    println!("Memasang LabLock...\n");

    // 1. Salin program ke Program Files.
    let here = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from));
    let Some(here) = here else {
        eprintln!("Tidak bisa menentukan lokasi program.");
        return 1;
    };
    let _ = util::run("taskkill", &["/F", "/IM", "lablock-agent.exe"]);
    std::thread::sleep(std::time::Duration::from_millis(500));
    if let Err(e) = std::fs::create_dir_all(INSTALL_DIR) {
        eprintln!("  [GAGAL] buat {INSTALL_DIR}: {e}");
        return 1;
    }
    for f in ["lablock.exe", "lablock-agent.exe"] {
        let src = here.join(f);
        let dst = PathBuf::from(INSTALL_DIR).join(f);
        if src == dst {
            continue;
        }
        match std::fs::copy(&src, &dst) {
            Ok(_) => println!("  [OK] {f} -> {INSTALL_DIR}"),
            Err(e) => {
                eprintln!("  [GAGAL] salin {f}: {e}");
                eprintln!("  Pastikan lablock.exe dan lablock-agent.exe ada di folder yang sama.");
                return 1;
            }
        }
    }

    // 2. Konfigurasi.
    match cfg.write_with_comments() {
        Ok(_) => println!("  [OK] Konfigurasi ditulis: {CONFIG_PATH}"),
        Err(e) => {
            eprintln!("  [GAGAL] tulis konfigurasi: {e}");
            return 1;
        }
    }
    for l in policy::set_folder_permissions(&cfg) {
        println!("{l}");
    }

    // 3. Kebijakan Windows & autostart.
    for l in policy::apply_machine_policies() {
        println!("{l}");
    }
    for l in policy::register_autostart() {
        println!("{l}");
    }

    println!("\nSelesai. Akun yang TIDAK dikunci: {}", cfg.exempt_users.join(", "));
    println!("Folder proyek mahasiswa: {}", cfg.project_folder);
    println!("\nLangkah berikutnya:");
    println!("  1. Pastikan akun mahasiswa adalah akun Standard (bukan Administrator).");
    println!("  2. Periksa/ubah {CONFIG_PATH} bila perlu.");
    println!("  3. Login dengan akun mahasiswa untuk menguji (atau restart).");
    0
}

fn uninstall() -> i32 {
    if !need_admin() {
        return 1;
    }
    println!("Menghapus LabLock...");
    // Matikan dulu agar agen yang masih jalan membersihkan pengaturan pengguna.
    if let Ok(mut cfg) = Config::load() {
        cfg.enabled = false;
        let _ = cfg.write_with_comments();
    }
    policy::unregister_autostart();
    policy::remove_machine_policies();
    let _ = util::run("taskkill", &["/F", "/IM", "lablock-agent.exe"]);
    std::thread::sleep(std::time::Duration::from_millis(500));
    let _ = std::fs::remove_file(PathBuf::from(INSTALL_DIR).join("lablock-agent.exe"));
    let _ = std::fs::remove_dir_all(DATA_DIR);
    println!("  [OK] Autostart, kebijakan, dan konfigurasi dihapus.");
    println!("  Hapus folder {INSTALL_DIR} secara manual jika masih ada.");
    println!();
    println!("CATATAN: pembatasan Explorer per-akun mahasiswa (sembunyikan drive, Task");
    println!("Manager, dll.) dicabut otomatis jika Anda menjalankan 'lablock disable'");
    println!("dan setiap akun mahasiswa login sekali SEBELUM uninstall.");
    0
}

fn set_enabled(on: bool) -> i32 {
    if !need_admin() {
        return 1;
    }
    let mut cfg = match Config::load() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}\nJalankan 'lablock install' dulu.");
            return 1;
        }
    };
    cfg.enabled = on;
    if let Err(e) = cfg.write_with_comments() {
        eprintln!("Gagal menyimpan: {e}");
        return 1;
    }
    if on {
        policy::apply_machine_policies();
        println!("LabLock AKTIF. Berlaku dalam beberapa detik di semua sesi.");
    } else {
        policy::remove_machine_policies();
        println!("LabLock NONAKTIF. Pembatasan dicabut dalam beberapa detik.");
    }
    0
}

fn status() -> i32 {
    match Config::load() {
        Ok(c) => {
            println!("Status          : {}", if c.enabled { "AKTIF" } else { "NONAKTIF" });
            println!("Folder proyek   : {}", c.project_folder);
            println!("Akun dikecualikan: {}", c.exempt_users.join(", "));
            println!("Folder aplikasi : {}", c.allowed_paths.join(" ; "));
            println!("Exe di proyek   : {}", if c.allow_exe_in_project_folder { "boleh" } else { "diblokir" });
            println!("Sembunyikan drive lain: {}", if c.hide_other_drives { "ya" } else { "tidak" });
            let (running, _) = util::run("cmd", &["/C", "tasklist /FI \"IMAGENAME eq lablock-agent.exe\" | find /I \"lablock-agent\""]);
            println!("Agen berjalan   : {}", if running { "ya" } else { "tidak" });
            0
        }
        Err(e) => {
            eprintln!("{e}\nLabLock belum dipasang. Jalankan 'lablock install'.");
            1
        }
    }
}

fn check(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        eprintln!("Pemakaian: lablock check \"C:\\path\\program.exe\"");
        return 1;
    };
    let cfg = Config::load().unwrap_or_default();
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    if cfg.is_blocked_name(name) {
        println!("DIBLOKIR (ada di daftar blocked_programs)");
    } else if cfg.is_program_allowed(path) {
        if cfg.is_blocked_from_shell(name) {
            println!("DIIZINKAN hanya jika dibuka oleh aplikasi lain (blocked_from_shell)");
        } else {
            println!("DIIZINKAN");
        }
    } else {
        println!("DIBLOKIR (bukan di folder aplikasi yang diizinkan)");
    }
    0
}
}
#[cfg(windows)]
fn main() { app::main(); }
