//! LabLock: pengunci komputer laboratorium Windows.
//!
//! - `lablock.exe`       : alat admin (install / uninstall / enable / disable / status / check)
//! - `lablock-agent.exe` : agen tanpa jendela yang berjalan di setiap sesi mahasiswa

#[cfg(windows)]
pub mod agent;
pub mod config;
#[cfg(windows)]
pub mod policy;
pub mod util;
