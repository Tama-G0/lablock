# LabLock — Pengunci Komputer Laboratorium (Windows)

Aplikasi Rust untuk komputer lab agar mahasiswa:

- **tidak bisa menginstal aplikasi** (installer .exe/.msi, Microsoft Store, winget diblokir),
- **hanya bisa memakai aplikasi yang sudah diinstal admin** (program di luar `C:\Program Files`, `C:\Program Files (x86)`, `C:\Windows` langsung ditutup),
- **tidak bisa menjelajah File Explorer** kecuali **satu folder proyek** (jendela Explorer yang membuka lokasi lain otomatis dikembalikan ke folder proyek; drive lain disembunyikan),
- tidak bisa membuka Task Manager, Registry Editor, Control Panel, Run, dan CMD/PowerShell dari Start Menu.

Akun admin/dosen tidak terkena penguncian.

## Isi paket

| File | Fungsi |
|---|---|
| `lablock-admin.exe` | **Aplikasi admin dengan tampilan jendela** (pasang, atur, aktif/nonaktif, cek program, uninstall) |
| `lablock.exe` | Alat admin versi baris perintah (untuk skrip) |
| `lablock-agent.exe` | Agen tanpa jendela yang berjalan otomatis di setiap akun saat login |
| `src/` | Kode sumber Rust |

## Cara pasang (per komputer lab)

1. **Pastikan akun mahasiswa bertipe *Standard User*, bukan Administrator.** Ini wajib: akun Administrator bisa mencabut pembatasan apa pun.
2. Salin ketiga file .exe ke satu folder (misal flashdisk atau `C:\Temp`).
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
lablock uninstall                  # hapus
```

## Mengatur aturan

Semua aturan ada di `C:\ProgramData\LabLock\config.toml` (hanya admin yang bisa mengubah; isinya ada komentar penjelasan). Perubahan berlaku otomatis dalam ±3 detik tanpa restart. Yang paling sering diubah:

- `project_folder` — folder proyek mahasiswa. **Taruh di drive selain C:** (misal `D:\Proyek`) supaya drive C: bisa disembunyikan dari Explorer dan dialog Open/Save.
- `allowed_paths` — tambahkan folder jika ada aplikasi resmi yang terpasang di luar Program Files (contoh: VS Code versi *User Installer* di `C:\Users\<nama>\AppData\Local\Programs\`). Lebih baik pasang versi *System Installer*.
- `allow_exe_in_project_folder` — ubah ke `true` untuk mata kuliah pemrograman yang perlu menjalankan .exe hasil kompilasi (C/C++, dll.). Bawaan `false` karena mahasiswa bisa menyalin aplikasi portable ke folder proyek.
- `blocked_from_shell` — CMD/PowerShell diblokir jika dibuka dari Start Menu, tetapi tetap boleh dipakai oleh IDE (terminal VS Code, compiler Code::Blocks, dll.).

## Cara kerja

- **Saat install (tingkat komputer):** kebijakan Windows `DisableMSI` dan `DisableUserInstalls` (blokir installer .msi), `RemoveWindowsStore`, izin folder konfigurasi hanya untuk admin, dan agen didaftarkan agar berjalan saat login (Run key) serta dinyalakan ulang tiap 1 menit oleh Task Scheduler jika ditutup.
- **Agen (tiap akun mahasiswa):**
  - tiap 0,5 detik memeriksa semua proses milik pengguna; program yang lokasinya di luar folder aplikasi resmi, atau ada di daftar blokir, langsung ditutup dan muncul pesan peringatan;
  - memeriksa semua jendela File Explorer; yang membuka lokasi di luar folder proyek (This PC, Desktop, Downloads, drive lain, USB) dialihkan ke folder proyek;
  - memasang pembatasan Explorer per akun: sembunyikan drive lain, matikan Run, Control Panel, Folder Options, Task Manager, Registry Editor. Jika dihapus, dipasang lagi dalam 10 detik.

## Batasan yang perlu diketahui

LabLock adalah lapisan pengaman praktis, bukan pengganti kebijakan resmi Windows. Untuk keamanan maksimal, kombinasikan dengan:

- **Akun Standard User** untuk mahasiswa (wajib).
- **AppLocker / Windows Defender Application Control** (Windows Pro/Education/Enterprise) jika ingin pemblokiran di tingkat kernel.
- Mahasiswa yang mahir masih bisa menutup agen lewat terminal di dalam IDE; agen akan hidup lagi dalam ≤1 menit melalui Task Scheduler.
- Dialog Open/Save di dalam aplikasi masih bisa menampilkan folder di drive yang sama dengan folder proyek (misal `D:\` lainnya). Gunakan drive/partisi khusus untuk proyek jika perlu.
- Pembatasan per akun dicabut otomatis saat akun login setelah `lablock disable`. Jalankan `disable` dan biarkan akun mahasiswa login sekali sebelum `uninstall`.

## Build dari kode sumber

Di Windows (dengan Rust terpasang dari https://rustup.rs):

```
cargo build --release
```

Hasil: `lablock-admin.exe`, `lablock.exe`, dan `lablock-agent.exe` di `target\release\`.

Setiap push ke `main` juga di-build otomatis oleh GitHub Actions (lihat tab Actions → Artifacts). Tag `v*` akan menerbitkan `LabLock.zip` di Releases.

Cross-compile dari Linux: `rustup target add x86_64-pc-windows-gnu`, pasang `gcc-mingw-w64-x86-64`, lalu `cargo build --release --target x86_64-pc-windows-gnu`.
