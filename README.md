# LabLock — Pengunci Komputer Laboratorium (Windows)

**PSDKU Politeknik Negeri Pontianak di Kabupaten Sukamara**

Aplikasi Rust untuk komputer lab agar mahasiswa:

- **tidak bisa menginstal aplikasi** (installer .exe/.msi, Microsoft Store, winget diblokir),
- **hanya bisa memakai aplikasi yang sudah diinstal admin** (program di luar `C:\Program Files`, `C:\Program Files (x86)`, `C:\Windows` langsung ditutup),
- **tidak bisa menjelajah File Explorer** kecuali **satu folder proyek** (jendela Explorer yang membuka lokasi lain otomatis dikembalikan ke folder proyek; drive lain disembunyikan),
- tidak bisa membuka Task Manager, Registry Editor, Control Panel, Run, dan CMD/PowerShell dari Start Menu,
- **wajib mengisi NIM dan nama saat login** (tercatat di log), dan mendapat **subfolder proyek sendiri**,
- tidak bisa mengganti wallpaper, tema, tampilan, dan taskbar.

Dosen bisa **membuka kunci sementara** langsung di PC mahasiswa dengan **Ctrl+Alt+Shift+L** + password. Pengaturan bisa di-**export/import** antar PC lab.

Akun admin/dosen tidak terkena penguncian.

## Isi paket

| File | Fungsi |
|---|---|
| `lablock-admin.exe` | **Aplikasi admin dengan tampilan jendela** (pasang, atur, aktif/nonaktif, log, cek program, uninstall). Juga menampilkan layar NIM dan jendela buka-kunci di akun mahasiswa. |
| `lablock.exe` | Alat admin versi baris perintah (untuk skrip) |
| `lablock-service.exe` | Windows Service (berjalan sebagai SYSTEM): memblokir program di semua akun, mencatat log, dan menjaga agen tetap hidup. Tidak bisa ditutup mahasiswa. |
| `lablock-agent.exe` | Agen tanpa jendela di setiap akun: mengunci File Explorer ke folder proyek dan memasang pembatasan per akun |
| `src/` | Kode sumber Rust |

## Cara pasang (per komputer lab)

1. **Pastikan akun mahasiswa bertipe *Standard User*, bukan Administrator.** Ini wajib: akun Administrator bisa mencabut pembatasan apa pun.
2. Salin keempat file .exe ke satu folder (misal flashdisk atau `C:\Temp`).
3. Klik dua kali **`lablock-admin.exe`** dan pilih **Yes** di jendela UAC. Pilih folder proyek, periksa daftar akun yang tidak dikunci, lalu klik **Pasang LabLock**.

   Setelah terpasang, aplikasi ini ada di `C:\Program Files\LabLock\lablock-admin.exe`. Bukalah dari akun admin untuk mengubah pengaturan, mengaktifkan/menonaktifkan penguncian, mengecek program, atau uninstall.

   **Alternatif lewat baris perintah:** buka Command Prompt → Run as administrator, masuk ke folder itu, lalu jalankan:

   ```
   lablock install --folder "D:\Proyek"
   ```

   Opsi `--exempt NamaAkun` bisa ditambahkan untuk akun dosen lain yang tidak dikunci. Akun yang menjalankan perintah install otomatis dikecualikan.
4. Logout, lalu login dengan akun mahasiswa untuk menguji.

Perintah lain (semua dari CMD admin):

```
lablock status                     # lihat status
lablock disable                    # matikan sementara (misal saat ujian khusus / maintenance)
lablock enable                     # aktifkan lagi
lablock check "C:\path\app.exe"    # cek apakah sebuah program boleh jalan
lablock log 50                     # 50 aktivitas terakhir
lablock export D:\lab.toml         # simpan pengaturan untuk PC lain
lablock import D:\lab.toml         # pakai pengaturan dari PC lain
lablock set-password RAHASIA       # atur password buka-kunci
lablock uninstall                  # hapus (satu langkah)
```

## Mengatur aturan

Semua aturan ada di `C:\ProgramData\LabLock\config.toml` (hanya admin yang bisa mengubah; isinya ada komentar penjelasan). Perubahan berlaku otomatis dalam ±3 detik tanpa restart. Yang paling sering diubah:

- `project_folder` — folder proyek mahasiswa. **Taruh di drive selain C:** (misal `D:\Proyek`) supaya drive C: bisa disembunyikan dari Explorer dan dialog Open/Save.
- `allowed_paths` — tambahkan folder jika ada aplikasi resmi yang terpasang di luar Program Files (contoh: VS Code versi *User Installer* di `C:\Users\<nama>\AppData\Local\Programs\`). Lebih baik pasang versi *System Installer*.
- `allow_exe_in_project_folder` — ubah ke `true` untuk mata kuliah pemrograman yang perlu menjalankan .exe hasil kompilasi (C/C++, dll.). Bawaan `false` karena mahasiswa bisa menyalin aplikasi portable ke folder proyek.
- `blocked_from_shell` — CMD/PowerShell diblokir jika dibuka dari Start Menu, tetapi tetap boleh dipakai oleh IDE (terminal VS Code, compiler Code::Blocks, dll.).

## Cara kerja

- **Saat install (tingkat komputer):** kebijakan Windows `DisableMSI` dan `DisableUserInstalls` (blokir installer .msi), `RemoveWindowsStore`, izin folder konfigurasi dan log hanya untuk admin, lalu memasang **service LabLock** yang otomatis berjalan saat komputer dinyalakan.
- **Service LabLock (SYSTEM, tidak bisa ditutup mahasiswa):**
  - tiap 0,5 detik memeriksa semua proses di semua akun yang login; program di luar folder aplikasi resmi, atau di daftar blokir, langsung ditutup dan muncul pesan peringatan;
  - mencatat setiap pemblokiran ke **log aktivitas** (lihat di bawah);
  - menjalankan ulang `lablock-agent.exe` dalam ±3 detik jika ditutup;
  - jika service sendiri berhenti karena error, Windows menyalakannya lagi otomatis.
- **Agen (tiap akun):**
  - memeriksa semua jendela File Explorer; yang membuka lokasi di luar folder proyek (This PC, Desktop, Downloads, drive lain, USB) dialihkan ke folder proyek;
  - memasang pembatasan Explorer per akun: sembunyikan drive lain, matikan Run, Control Panel, Folder Options, Task Manager, Registry Editor. Jika dihapus, dipasang lagi dalam 10 detik.

## Identitas mahasiswa (NIM)

Jika `require_identity` aktif (bawaan), setiap kali mahasiswa login muncul **layar penuh "Masukkan identitas Anda"** berisi kolom NIM dan nama. Layar ini tidak bisa ditutup sebelum diisi. NIM dan nama ikut tercatat di log, termasuk catatan "Login mahasiswa" (bisa dipakai sebagai daftar hadir).

Jika `per_student_folder` aktif (bawaan), File Explorer mahasiswa dikunci ke `D:\Proyek\<NIM>` miliknya sendiri. Folder dibuat otomatis.

> Catatan: jika semua mahasiswa memakai **satu akun Windows yang sama**, subfolder hanya dikunci di File Explorer. Dialog Open/Save di aplikasi tertentu masih bisa membuka folder teman di drive yang sama. Untuk pemisahan penuh, gunakan akun Windows per mahasiswa.

## Buka kunci sementara (dosen)

1. Atur password di aplikasi admin → **Lainnya → Password buka kunci sementara** (sekali saja per PC, atau ikut lewat Import).
2. Di PC mahasiswa, tekan **Ctrl+Alt+Shift+L**, ketik password, lalu pilih lama waktunya (15 menit sampai 2 jam).
3. Selama terbuka, semua pembatasan dicabut untuk sesi itu saja. Setelah waktunya habis, atau setelah menekan **Kunci sekarang**, kunci aktif lagi dan program yang dibuka selama itu ditutup.

Password diperiksa oleh service SYSTEM dengan kunci rahasia yang hanya bisa dibaca admin, jadi mahasiswa tidak bisa memalsukannya. Setiap buka/kunci kembali tercatat di log.

## Nama instansi & logo

Logo Polnep dipakai sebagai ikon aplikasi dan tampil di aplikasi admin, layar login mahasiswa, dan jendela buka-kunci. Nama instansi dan nama laboratorium bisa diubah di aplikasi admin → **Tampilan** (`institution_name`, `lab_name`). Untuk mengganti logo, ganti `assets/logo.png` dan `assets/lablock.ico` lalu build ulang.

## Kunci tampilan

`lock_appearance` (bawaan aktif) mengunci wallpaper, tema, pengaturan tampilan, Start Menu, dan taskbar. Wallpaper lab bisa dipasang di aplikasi admin → **Tampilan**.

## Export / Import pengaturan

Atur satu PC lab, lalu aplikasi admin → **Lainnya → Export pengaturan** ke flashdisk. Di PC lain, klik **Import pengaturan dari file** di halaman Pasang (atau di Lainnya bila sudah terpasang). Password buka-kunci ikut terbawa, jadi simpan file export dengan aman.

## Log aktivitas

Setiap program yang diblokir dicatat: **waktu, nama komputer, NIM & nama mahasiswa, akun, program, lokasi file, dan alasan**. Login mahasiswa serta buka/kunci sementara juga dicatat. Lihat di aplikasi admin → **Log Aktivitas** (ada pencarian dan jumlah pemblokiran hari ini), atau lewat `lablock log`.

File log ada di `C:\ProgramData\LabLock\logs\`, satu file `.csv` per bulan (misal `2026-12.csv`) yang bisa langsung dibuka di Excel. Folder ini hanya bisa dibaca admin.

## Batasan yang perlu diketahui

LabLock adalah lapisan pengaman praktis, bukan pengganti kebijakan resmi Windows. Untuk keamanan maksimal, kombinasikan dengan:

- **Akun Standard User** untuk mahasiswa (wajib).
- **AppLocker / Windows Defender Application Control** (Windows Pro/Education/Enterprise) jika ingin pemblokiran di tingkat kernel.
- Pemblokiran program ditangani service SYSTEM yang tidak bisa ditutup mahasiswa. Agen (kunci File Explorer) masih bisa ditutup lewat terminal IDE, tetapi dihidupkan lagi oleh service dalam ±3 detik.
- Folder OneDrive per akun (`C:\Users\*\AppData\Local\Microsoft\OneDrive\`) diizinkan secara bawaan agar OneDrive tidak terus diblokir saat login. Hapus dari daftar jika OneDrive tidak dipakai di lab.
- Dialog Open/Save di dalam aplikasi masih bisa menampilkan folder di drive yang sama dengan folder proyek (misal `D:\` lainnya). Gunakan drive/partisi khusus untuk proyek jika perlu.


## Uninstall

Cukup satu langkah, dari akun admin:

- **Settings → Apps → LabLock → Uninstall**, atau
- **LabLock Admin → Lainnya → Uninstall LabLock…**

lalu klik **Uninstall** di jendela konfirmasi. LabLock otomatis mematikan penguncian, menghapus service, **mencabut pembatasan dari semua akun mahasiswa** (tanpa perlu login satu per satu), menyalin log ke Desktop (opsional), dan menghapus folder program. Restart komputer setelahnya. Folder proyek mahasiswa tidak ikut dihapus.

## Build dari kode sumber

Di Windows (dengan Rust terpasang dari https://rustup.rs):

```
cargo build --release
```

Hasil: `lablock-admin.exe`, `lablock.exe`, `lablock-service.exe`, dan `lablock-agent.exe` di `target\release\`.

Setiap push ke `main` juga di-build otomatis oleh GitHub Actions (lihat tab Actions → Artifacts). Tag `v*` akan menerbitkan `LabLock.zip` di Releases.

Cross-compile dari Linux: `rustup target add x86_64-pc-windows-gnu`, pasang `gcc-mingw-w64-x86-64`, lalu `cargo build --release --target x86_64-pc-windows-gnu`.
