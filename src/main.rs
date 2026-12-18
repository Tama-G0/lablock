//! lablock.exe — alat admin baris perintah. Untuk tampilan jendela, pakai lablock-admin.exe.
#[cfg(not(windows))]
fn main() {
    eprintln!("LabLock hanya untuk Windows.");
}

#[cfg(windows)]
fn main() {
    use lablock::config::Config;
    use lablock::admin;

    const HELP: &str = r#"LabLock - pengunci komputer laboratorium

Lebih mudah: buka lablock-admin.exe (tampilan jendela).
Perintah di bawah dijalankan dari Command Prompt "Run as administrator".

  lablock install [--folder D:\Proyek] [--exempt NAMA_AKUN ...]
  lablock enable | disable | status | uninstall
  lablock check "C:\path\program.exe"
  lablock log [JUMLAH]      tampilkan aktivitas terakhir (bawaan 20)
  lablock export FILE       simpan pengaturan ke file (untuk PC lain)
  lablock import FILE       pakai pengaturan dari file
  lablock set-password PW   atur password buka-kunci (Ctrl+Alt+Shift+L di PC mahasiswa)
"#;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(|s| s.to_lowercase()).unwrap_or_default();
    let print = |(ok, log): (bool, Vec<String>)| {
        for l in log {
            println!("  {l}");
        }
        if ok { 0 } else { 1 }
    };
    let code = match cmd.as_str() {
        "install" => {
            let mut cfg = admin::initial_config();
            let mut i = 1;
            while i < args.len() {
                match args[i].to_lowercase().as_str() {
                    "--folder" if i + 1 < args.len() => cfg.project_folder = args[i + 1].clone(),
                    "--exempt" if i + 1 < args.len() => {
                        if !cfg.is_exempt_user(&args[i + 1]) {
                            cfg.exempt_users.push(args[i + 1].clone());
                        }
                    }
                    other => {
                        eprintln!("Argumen tidak dikenal: {other}\n\n{HELP}");
                        std::process::exit(1);
                    }
                }
                i += 2;
            }
            println!("Memasang LabLock...");
            print(admin::install(&cfg))
        }
        "uninstall" => print(admin::uninstall(true)),
        "enable" | "disable" => match admin::set_enabled(cmd == "enable") {
            Ok(m) => { println!("{m}"); 0 }
            Err(e) => { eprintln!("{e}"); 1 }
        },
        "status" => match Config::load() {
            Ok(c) => {
                println!("Status            : {}", if c.enabled { "AKTIF" } else { "NONAKTIF" });
                println!("Folder proyek     : {}", c.project_folder);
                println!("Akun dikecualikan : {}", c.exempt_users.join(", "));
                println!("Service (SYSTEM)  : {}", match admin::service_running() {
                    Some(true) => "berjalan",
                    Some(false) => "BERHENTI",
                    None => "belum terpasang",
                });
                println!("Agen berjalan     : {}", if admin::agent_running() { "ya" } else { "tidak" });
                0
            }
            Err(e) => { eprintln!("{e}"); 1 }
        },
        "check" => match args.get(1) {
            Some(p) => {
                let cfg = Config::load().unwrap_or_default();
                println!("{}", admin::check_program(&cfg, p).1);
                0
            }
            None => { eprintln!("Pemakaian: lablock check \"C:\\path\\program.exe\""); 1 }
        },
        "export" | "import" | "set-password" if args.len() < 2 => {
            eprintln!("Pemakaian: lablock {cmd} <{}>", if cmd == "set-password" { "PASSWORD" } else { "FILE" });
            1
        }
        "export" => match Config::load().and_then(|c| admin::export_to(&c, &args[1])) {
            Ok(m) => { println!("{m}"); 0 }
            Err(e) => { eprintln!("{e}"); 1 }
        },
        "import" => match admin::import_from(&args[1]) {
            Ok((_, m)) => { println!("{m}"); 0 }
            Err(e) => { eprintln!("{e}"); 1 }
        },
        "set-password" => match Config::load().and_then(|mut c| admin::set_unlock_password(&mut c, &args[1])) {
            Ok(m) => { println!("{m}"); 0 }
            Err(e) => { eprintln!("{e}"); 1 }
        },
        "log" => {
            let n = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(20);
            let entries = admin::recent_log(n);
            if entries.is_empty() {
                println!("Belum ada program yang diblokir.");
            }
            for e in entries.iter().rev() {
                let who = if e.student.is_empty() { e.user.clone() } else { format!("{} [{}]", e.user, e.student) };
                if e.program == "-" {
                    println!("{}  {:<12} {:<30} {}", e.time, e.computer, who, e.reason);
                } else {
                    println!("{}  {:<12} {:<30} DIBLOKIR {}  ({})", e.time, e.computer, who, e.program, e.path);
                }
            }
            0
        }
        _ => { println!("{HELP}"); 0 }
    };
    std::process::exit(code);
}
