//! Windows BitLocker / Device Encryption detection for the system volume.

use softlock_core::DiskEncryption;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Queries the system volume's BitLocker / Device Encryption status on Windows.
/// Never panics; returns [`DiskEncryption::Unknown`] if `manage-bde.exe` is
/// unavailable, access is denied, or the output cannot be interpreted.
pub fn query_system_volume_encryption() -> DiskEncryption {
    #[cfg(windows)]
    {
        let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
        let drive = if drive.ends_with(':') {
            drive
        } else {
            format!("{drive}:")
        };
        let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
        let bde_path = std::path::Path::new(&system_root)
            .join("System32")
            .join("manage-bde.exe");
        let output = std::process::Command::new(&bde_path)
            .args(["-status", &drive])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        match output {
            Ok(out) => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                softlock_core::parse_manage_bde_status(&stdout)
            }
            Err(_) => DiskEncryption::Unknown,
        }
    }
    #[cfg(not(windows))]
    {
        DiskEncryption::Unknown
    }
}
