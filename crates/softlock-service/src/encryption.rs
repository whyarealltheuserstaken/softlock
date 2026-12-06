//! Windows BitLocker / Device Encryption detection for the system volume.

use std::sync::atomic::{AtomicU8, Ordering};

use softlock_core::DiskEncryption;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const STATE_UNINIT: u8 = 0;
const STATE_PENDING: u8 = 1;
const STATE_ON: u8 = 2;
const STATE_OFF: u8 = 3;
const STATE_UNKNOWN: u8 = 4;

static CACHED_STATUS: AtomicU8 = AtomicU8::new(STATE_UNINIT);

fn encode(status: DiskEncryption) -> u8 {
    match status {
        DiskEncryption::On => STATE_ON,
        DiskEncryption::Off => STATE_OFF,
        DiskEncryption::Unknown | DiskEncryption::Unsupported => STATE_UNKNOWN,
    }
}

fn decode(code: u8) -> DiskEncryption {
    match code {
        STATE_ON => DiskEncryption::On,
        STATE_OFF => DiskEncryption::Off,
        _ => DiskEncryption::Unknown,
    }
}

/// Queries the system volume's BitLocker / Device Encryption status on Windows
/// synchronously and caches the result for subsequent non-blocking reads.
/// Never panics; returns [`DiskEncryption::Unknown`] if `manage-bde.exe` is
/// unavailable, access is denied, or the output cannot be interpreted.
pub fn query_system_volume_encryption() -> DiskEncryption {
    let status = query_uncached();
    CACHED_STATUS.store(encode(status), Ordering::Release);
    status
}

/// Non-blocking read suitable for calling inside `GetStatus` while holding the
/// service authority lock. Triggers at most one background probe per process
/// and never blocks the caller on subprocess I/O.
pub fn cached_system_volume_encryption() -> DiskEncryption {
    let current = CACHED_STATUS.load(Ordering::Acquire);
    if current == STATE_UNINIT
        && CACHED_STATUS
            .compare_exchange(
                STATE_UNINIT,
                STATE_PENDING,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok()
    {
        let _ = std::thread::Builder::new()
            .name("softlock-encryption-probe".to_string())
            .spawn(|| {
                let status = query_uncached();
                CACHED_STATUS.store(encode(status), Ordering::Release);
            });
    }
    decode(current)
}

fn query_uncached() -> DiskEncryption {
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
