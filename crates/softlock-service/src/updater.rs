//! Service-side update verification and MSI installation.
//!
//! The Service never initiates outbound network traffic. The App downloads the
//! manifest, signature, and installer artifact, then sends `InstallUpdate`.
//! This module copies the staged artifact into a Service-owned directory,
//! verifies the Ed25519 (minisign) signatures and SHA-256 checksum over the
//! copied bytes (eliminating TOCTOU swaps), enforces channel and downgrade
//! rules, and invokes the installer only while Unlocked.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use softlock_core::{
    DEV_PUBLIC_KEY, MAX_ARTIFACT_BYTES, STABLE_PUBLIC_KEY, UpdateChannel, UpdateManifest,
    verify_install_bundle,
};

/// Executes the verified installer package.
pub trait UpdateInstaller: Send + Sync {
    fn install_verified(&self, version: &str, staged_msi: &Path) -> Result<(), String>;
}

/// Production Windows installer runner invoking canonical
/// `%SystemRoot%\System32\msiexec.exe /i <path> /qn /norestart REBOOT=ReallySuppress /l*v <log>`.
pub struct MsiExecInstaller;

impl UpdateInstaller for MsiExecInstaller {
    #[cfg(windows)]
    fn install_verified(&self, version: &str, staged_msi: &Path) -> Result<(), String> {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let Some(path_str) = staged_msi.to_str() else {
            return Err("staged installer path is not valid UTF-8".to_string());
        };
        let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
        let msiexec = Path::new(&system_root).join("System32").join("msiexec.exe");
        let log_path = crate::authority::service_data_directory().join("update-install.log");
        let log_str = log_path.to_string_lossy().into_owned();
        let relaunch_flag = crate::authority::service_data_directory().join("relaunch-app.flag");
        let _ = fs::write(&relaunch_flag, version.as_bytes());

        let mut child = Command::new(&msiexec)
            .args([
                "/i",
                path_str,
                "/qn",
                "/norestart",
                "REBOOT=ReallySuppress",
                "/l*v",
                &log_str,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|err| {
                let _ = fs::remove_file(&relaunch_flag);
                format!("failed to start installer: {err}")
            })?;

        let staged_cleanup = staged_msi.to_path_buf();
        let ver = version.to_string();
        std::thread::spawn(move || {
            let result = match child.wait() {
                Ok(status) => match status.code() {
                    Some(0) => "ok",
                    Some(3010) => "reboot-required",
                    _ => "failed",
                },
                Err(_) => "wait-failed",
            };
            crate::log::audit("update-install", &[("version", &ver), ("result", result)]);
            let _ = fs::remove_file(&staged_cleanup);
        });
        Ok(())
    }

    #[cfg(not(windows))]
    fn install_verified(&self, _version: &str, _staged_msi: &Path) -> Result<(), String> {
        Err("MSI updates run on Windows".to_string())
    }
}

/// Service-side updater configuration (keys, current version, staging dir, runner).
pub struct ServiceUpdater {
    current_version: String,
    stable_public_key: String,
    dev_public_key: String,
    staging_dir: PathBuf,
    installer: Arc<dyn UpdateInstaller>,
}

impl ServiceUpdater {
    pub fn production() -> Self {
        let staging_dir = crate::authority::service_data_directory().join("update-staging");
        Self {
            current_version: env!("CARGO_PKG_VERSION").to_string(),
            stable_public_key: STABLE_PUBLIC_KEY.to_string(),
            dev_public_key: DEV_PUBLIC_KEY.to_string(),
            staging_dir,
            installer: Arc::new(MsiExecInstaller),
        }
    }

    pub fn custom(
        current_version: impl Into<String>,
        stable_public_key: impl Into<String>,
        dev_public_key: impl Into<String>,
        staging_dir: PathBuf,
        installer: Arc<dyn UpdateInstaller>,
    ) -> Self {
        Self {
            current_version: current_version.into(),
            stable_public_key: stable_public_key.into(),
            dev_public_key: dev_public_key.into(),
            staging_dir,
            installer,
        }
    }

    fn public_key(&self, channel: UpdateChannel) -> &str {
        match channel {
            UpdateChannel::Stable => &self.stable_public_key,
            UpdateChannel::Dev => &self.dev_public_key,
        }
    }

    /// Copies the candidate artifact into `staging_dir`, verifies manifest and
    /// artifact signatures + SHA-256 + version/downgrade policy over the copied
    /// bytes, and invokes the installer only if every check passes.
    #[allow(clippy::too_many_arguments)]
    pub fn verify_and_install(
        &self,
        active_channel: UpdateChannel,
        requested_version: &str,
        confirm_downgrade: bool,
        manifest_json: &str,
        manifest_sig: &str,
        artifact_source: &Path,
        artifact_sig: Option<&str>,
    ) -> Result<UpdateManifest, String> {
        reject_reparse_or_symlink(artifact_source)?;
        let meta = fs::symlink_metadata(artifact_source)
            .map_err(|_| "staged artifact cannot be inspected".to_string())?;
        if !meta.file_type().is_file() {
            return Err("staged artifact must be a regular file".to_string());
        }
        if meta.len() == 0 {
            return Err("update artifact is empty".to_string());
        }
        if meta.len() > MAX_ARTIFACT_BYTES {
            return Err("update artifact exceeds size limit".to_string());
        }

        let bytes =
            fs::read(artifact_source).map_err(|_| "failed to read staged artifact".to_string())?;

        // Copy into the Service-owned staging directory BEFORE invoking the
        // installer, verifying signatures over these exact copied bytes so a
        // medium-integrity caller cannot TOCTOU-swap the MSI.
        fs::create_dir_all(&self.staging_dir)
            .map_err(|_| "failed to prepare update staging directory".to_string())?;
        reject_reparse_or_symlink(&self.staging_dir)?;
        // Prune stale staged installers before writing the new verified package.
        if let Ok(entries) = fs::read_dir(&self.staging_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()) == Some("msi") {
                    let _ = fs::remove_file(&p);
                }
            }
        }
        let safe_ver: String = requested_version
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let staged_path = self.staging_dir.join(format!("update-{safe_ver}.msi"));
        if staged_path.exists() {
            reject_reparse_or_symlink(&staged_path)?;
            let _ = fs::remove_file(&staged_path);
        }

        let key = self.public_key(active_channel);
        let manifest = verify_install_bundle(
            key,
            active_channel,
            &self.current_version,
            requested_version,
            confirm_downgrade,
            manifest_json.as_bytes(),
            manifest_sig,
            &bytes,
            artifact_sig,
        )
        .map_err(|err| err.message())?;

        fs::write(&staged_path, &bytes)
            .map_err(|_| "failed to write verified installer to staging".to_string())?;

        if let Err(err) = self
            .installer
            .install_verified(&manifest.version, &staged_path)
        {
            let _ = fs::remove_file(&staged_path);
            return Err(err);
        }
        Ok(manifest)
    }
}

fn reject_reparse_or_symlink(path: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(path).map_err(|_| "path cannot be inspected".to_string())?;
    if meta.file_type().is_symlink() {
        return Err("symlinked update path is refused".to_string());
    }
    #[cfg(windows)]
    {
        if matches!(crate::secrets::is_reparse_point(path), Ok(true)) {
            return Err("reparse point update path is refused".to_string());
        }
    }
    Ok(())
}
