//! Signed update manifests, minisign Ed25519 verification, and version policy.
//!
//! No operating-system calls or network I/O live here. The Service calls these
//! functions directly to verify every manifest and downloaded installer before
//! installing.

use minisign_verify::{PublicKey, Signature};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::config::UpdateChannel;

/// Current update manifest schema version.
pub const UPDATE_MANIFEST_SCHEMA_VERSION: u32 = 1;

/// Maximum accepted manifest JSON size (64 KiB).
pub const MAX_MANIFEST_BYTES: usize = 64 * 1024;

/// Maximum accepted installer artifact size (256 MiB).
pub const MAX_ARTIFACT_BYTES: u64 = 256 * 1024 * 1024;

/// Default GitHub Releases base URL for the `stable` channel.
pub const DEFAULT_STABLE_BASE_URL: &str =
    "https://github.com/whyarealltheuserstaken/softlock/releases/latest/download";

/// Default GitHub Releases base URL for the `dev` channel.
pub const DEFAULT_DEV_BASE_URL: &str =
    "https://github.com/whyarealltheuserstaken/softlock/releases/download/dev-latest";

/// Embedded minisign public key for the `stable` channel.
///
/// The private half of this key never sits in CI secrets; stable releases are
/// signed locally by the maintainer (see `docs/RELEASING.md`). Replaced with
/// the offline release signing public key before v1 ships.
pub const STABLE_PUBLIC_KEY: &str = "RWS75coCa2NFqr0de3tMrTW5OxfSSCVQ7UTt44K9nBGK3yQohQjZ+YOY";

/// Embedded minisign public key for the `dev` channel.
///
/// Separate from `STABLE_PUBLIC_KEY` so the CI dev-channel signing secret can
/// never sign a stable release.
pub const DEV_PUBLIC_KEY: &str = "RWSFbZT43sRrXyUzvvMQjQSlHeVPXM1Z6r1Z5+aFiZZ8gdB3ti6FHZSt";

/// Static update manifest published per channel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateManifest {
    pub schema_version: u32,
    pub channel: UpdateChannel,
    pub version: String,
    pub notes: String,
    pub published_at: String,
    pub artifact_url: String,
    pub artifact_sha256: String,
    pub artifact_minisig: String,
}

/// Version comparison outcome against the installed version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateDecision {
    UpToDate,
    UpgradeAvailable { version: String, notes: String },
    DowngradeRequiresConfirmation { version: String, notes: String },
    DowngradeConfirmed { version: String, notes: String },
}

/// Errors produced while verifying an update manifest, version, or artifact.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateVerifyError {
    InvalidPublicKey,
    ManifestTooLarge,
    InvalidManifestSignature,
    MalformedManifest,
    UnsupportedSchema(u32),
    ChannelMismatch {
        expected: UpdateChannel,
        actual: UpdateChannel,
    },
    InvalidVersion(String),
    VersionMismatch {
        requested: String,
        manifest: String,
    },
    UpToDate,
    DowngradeRefused {
        current: String,
        target: String,
    },
    InvalidArtifactUrl,
    InvalidArtifactHash,
    EmptyArtifact,
    ArtifactTooLarge,
    ArtifactHashMismatch,
    InvalidArtifactSignature,
}

impl UpdateVerifyError {
    pub fn message(&self) -> String {
        match self {
            Self::InvalidPublicKey => "update public key is invalid".to_string(),
            Self::ManifestTooLarge => "update manifest exceeds size limit".to_string(),
            Self::InvalidManifestSignature => "invalid manifest signature".to_string(),
            Self::MalformedManifest => "malformed update manifest".to_string(),
            Self::UnsupportedSchema(v) => format!("unsupported update manifest schema {v}"),
            Self::ChannelMismatch { expected, actual } => format!(
                "update manifest channel {} does not match {}",
                channel_name(*actual),
                channel_name(*expected)
            ),
            Self::InvalidVersion(v) => format!("invalid semantic version: {v}"),
            Self::VersionMismatch {
                requested,
                manifest,
            } => format!("requested version {requested} does not match manifest {manifest}"),
            Self::UpToDate => "installed version is already up to date".to_string(),
            Self::DowngradeRefused { current, target } => {
                format!("downgrade from {current} to {target} requires explicit confirmation")
            }
            Self::InvalidArtifactUrl => "update manifest artifact URL is invalid".to_string(),
            Self::InvalidArtifactHash => "update manifest SHA-256 hash is malformed".to_string(),
            Self::EmptyArtifact => "update artifact is empty".to_string(),
            Self::ArtifactTooLarge => "update artifact exceeds size limit".to_string(),
            Self::ArtifactHashMismatch => "artifact checksum mismatch".to_string(),
            Self::InvalidArtifactSignature => "invalid artifact signature".to_string(),
        }
    }
}

/// Lowercase channel name used in filenames and URLs.
pub fn channel_name(channel: UpdateChannel) -> &'static str {
    match channel {
        UpdateChannel::Stable => "stable",
        UpdateChannel::Dev => "dev",
    }
}

/// Returns the embedded minisign public key for the given channel.
pub fn channel_public_key(channel: UpdateChannel) -> &'static str {
    match channel {
        UpdateChannel::Stable => STABLE_PUBLIC_KEY,
        UpdateChannel::Dev => DEV_PUBLIC_KEY,
    }
}

/// Returns the default base URL for the given channel on GitHub Releases.
pub fn default_channel_base_url(channel: UpdateChannel) -> &'static str {
    match channel {
        UpdateChannel::Stable => DEFAULT_STABLE_BASE_URL,
        UpdateChannel::Dev => DEFAULT_DEV_BASE_URL,
    }
}

/// Returns `(manifest_json_url, manifest_minisig_url)` under `base_url`.
pub fn manifest_urls(base_url: &str, channel: UpdateChannel) -> (String, String) {
    let base = base_url.trim_end_matches('/');
    let ch = channel_name(channel);
    (
        format!("{base}/manifest-{ch}.json"),
        format!("{base}/manifest-{ch}.json.minisig"),
    )
}

/// Lowercase hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

/// Verifies a minisign Ed25519 signature over `data`.
pub fn verify_minisign(
    public_key_b64: &str,
    data: &[u8],
    signature_box: &str,
) -> Result<(), UpdateVerifyError> {
    let pk = PublicKey::from_base64(public_key_b64.trim())
        .map_err(|_| UpdateVerifyError::InvalidPublicKey)?;
    let sig = Signature::decode(signature_box.trim())
        .map_err(|_| UpdateVerifyError::InvalidArtifactSignature)?;
    pk.verify(data, &sig, true)
        .map_err(|_| UpdateVerifyError::InvalidArtifactSignature)
}

/// Verifies a manifest's minisign signature and validates every schema field.
pub fn verify_manifest(
    public_key_b64: &str,
    expected_channel: UpdateChannel,
    manifest_json: &[u8],
    manifest_sig: &str,
) -> Result<UpdateManifest, UpdateVerifyError> {
    if manifest_json.len() > MAX_MANIFEST_BYTES {
        return Err(UpdateVerifyError::ManifestTooLarge);
    }
    let pk = PublicKey::from_base64(public_key_b64.trim())
        .map_err(|_| UpdateVerifyError::InvalidPublicKey)?;
    let sig = Signature::decode(manifest_sig.trim())
        .map_err(|_| UpdateVerifyError::InvalidManifestSignature)?;
    pk.verify(manifest_json, &sig, true)
        .map_err(|_| UpdateVerifyError::InvalidManifestSignature)?;

    let manifest: UpdateManifest =
        serde_json::from_slice(manifest_json).map_err(|_| UpdateVerifyError::MalformedManifest)?;
    if manifest.schema_version != UPDATE_MANIFEST_SCHEMA_VERSION {
        return Err(UpdateVerifyError::UnsupportedSchema(
            manifest.schema_version,
        ));
    }
    if manifest.channel != expected_channel {
        return Err(UpdateVerifyError::ChannelMismatch {
            expected: expected_channel,
            actual: manifest.channel,
        });
    }
    Version::parse(&manifest.version)
        .map_err(|_| UpdateVerifyError::InvalidVersion(manifest.version.clone()))?;
    if !valid_artifact_url(&manifest.artifact_url) {
        return Err(UpdateVerifyError::InvalidArtifactUrl);
    }
    if !valid_sha256_hex(&manifest.artifact_sha256) {
        return Err(UpdateVerifyError::InvalidArtifactHash);
    }
    if Signature::decode(manifest.artifact_minisig.trim()).is_err() {
        return Err(UpdateVerifyError::InvalidArtifactSignature);
    }
    Ok(manifest)
}

/// Evaluates whether `manifest` is an upgrade, up-to-date, or a downgrade.
pub fn decide_update(
    current_version: &str,
    manifest: &UpdateManifest,
    confirm_downgrade: bool,
) -> Result<UpdateDecision, UpdateVerifyError> {
    let current = Version::parse(current_version)
        .map_err(|_| UpdateVerifyError::InvalidVersion(current_version.to_string()))?;
    let target = Version::parse(&manifest.version)
        .map_err(|_| UpdateVerifyError::InvalidVersion(manifest.version.clone()))?;
    match target.cmp(&current) {
        std::cmp::Ordering::Greater => Ok(UpdateDecision::UpgradeAvailable {
            version: manifest.version.clone(),
            notes: manifest.notes.clone(),
        }),
        std::cmp::Ordering::Equal => Ok(UpdateDecision::UpToDate),
        std::cmp::Ordering::Less => {
            if confirm_downgrade {
                Ok(UpdateDecision::DowngradeConfirmed {
                    version: manifest.version.clone(),
                    notes: manifest.notes.clone(),
                })
            } else {
                Ok(UpdateDecision::DowngradeRequiresConfirmation {
                    version: manifest.version.clone(),
                    notes: manifest.notes.clone(),
                })
            }
        }
    }
}

/// Verifies an installer artifact's size, SHA-256 digest, and minisign signature.
pub fn verify_artifact(
    public_key_b64: &str,
    manifest: &UpdateManifest,
    artifact_bytes: &[u8],
    artifact_sig: Option<&str>,
) -> Result<(), UpdateVerifyError> {
    if artifact_bytes.is_empty() {
        return Err(UpdateVerifyError::EmptyArtifact);
    }
    if artifact_bytes.len() as u64 > MAX_ARTIFACT_BYTES {
        return Err(UpdateVerifyError::ArtifactTooLarge);
    }
    if !valid_sha256_hex(&manifest.artifact_sha256) {
        return Err(UpdateVerifyError::InvalidArtifactHash);
    }
    let actual_hash = sha256_hex(artifact_bytes);
    if !constant_time_eq(actual_hash.as_bytes(), manifest.artifact_sha256.as_bytes()) {
        return Err(UpdateVerifyError::ArtifactHashMismatch);
    }
    // Verify the minisign signature from the signed manifest AND any separately
    // supplied `.minisig` file so neither can be tampered with independently.
    verify_minisign(public_key_b64, artifact_bytes, &manifest.artifact_minisig)?;
    if let Some(sig) = artifact_sig {
        verify_minisign(public_key_b64, artifact_bytes, sig)?;
    }
    Ok(())
}

/// Complete Service-side verification for an `InstallUpdate` request.
#[allow(clippy::too_many_arguments)]
pub fn verify_install_bundle(
    public_key_b64: &str,
    expected_channel: UpdateChannel,
    current_version: &str,
    requested_version: &str,
    confirm_downgrade: bool,
    manifest_json: &[u8],
    manifest_sig: &str,
    artifact_bytes: &[u8],
    artifact_sig: Option<&str>,
) -> Result<UpdateManifest, UpdateVerifyError> {
    let manifest = verify_manifest(
        public_key_b64,
        expected_channel,
        manifest_json,
        manifest_sig,
    )?;
    if manifest.version != requested_version {
        return Err(UpdateVerifyError::VersionMismatch {
            requested: requested_version.to_string(),
            manifest: manifest.version,
        });
    }
    match decide_update(current_version, &manifest, confirm_downgrade)? {
        UpdateDecision::UpgradeAvailable { .. } | UpdateDecision::DowngradeConfirmed { .. } => {}
        UpdateDecision::UpToDate => return Err(UpdateVerifyError::UpToDate),
        UpdateDecision::DowngradeRequiresConfirmation { .. } => {
            return Err(UpdateVerifyError::DowngradeRefused {
                current: current_version.to_string(),
                target: manifest.version,
            });
        }
    }
    verify_artifact(public_key_b64, &manifest, artifact_bytes, artifact_sig)?;
    Ok(manifest)
}

fn valid_artifact_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 || trimmed.chars().any(char::is_whitespace) {
        return false;
    }
    trimmed.starts_with("https://")
        || trimmed.starts_with("http://127.0.0.1:")
        || trimmed.starts_with("http://localhost:")
}

fn valid_sha256_hex(hex: &str) -> bool {
    hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&a, &b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}
