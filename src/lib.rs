//! LabLock: pengunci komputer laboratorium Windows.
//!
//! - `lablock-admin.exe` : aplikasi admin dengan tampilan jendela
//! - `lablock.exe`       : alat admin baris perintah (install / uninstall / enable / disable / status / check)
//! - `lablock-service.exe`: Windows Service (SYSTEM) yang memblokir program & mencatat log
//! - `lablock-agent.exe` : agen di setiap sesi: kunci File Explorer & pembatasan per akun

#[cfg(windows)]
pub mod admin;
#[cfg(windows)]
pub mod agent;
pub mod activity_log;
pub mod config;
#[cfg(windows)]
pub mod policy;
#[cfg(windows)]
pub mod procs;
#[cfg(windows)]
pub mod service;
#[cfg(windows)]
pub mod session;
pub mod unlock;
pub mod util;
