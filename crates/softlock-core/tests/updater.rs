//! Seam 1 tests for signed update manifests, minisign verification, channels,
//! and downgrade policy.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use blake2::{Blake2b512, Digest as _};
use ed25519_dalek::{Signer as _, SigningKey};
use softlock_core::{
    DEV_PUBLIC_KEY, STABLE_PUBLIC_KEY, UPDATE_MANIFEST_SCHEMA_VERSION, UpdateChannel,
    UpdateDecision, UpdateManifest, UpdateVerifyError, channel_public_key, decide_update,
    manifest_urls, sha256_hex, verify_install_bundle, verify_manifest, verify_minisign,
};

struct TestKeypair {
    key_id: [u8; 8],
    signing: SigningKey,
}

impl TestKeypair {
    fn from_seed(seed: [u8; 32], key_id: [u8; 8]) -> Self {
        Self {
            key_id,
            signing: SigningKey::from_bytes(&seed),
        }
    }

    fn public_key_b64(&self) -> String {
        let mut raw = Vec::with_capacity(42);
        raw.extend_from_slice(b"Ed");
        raw.extend_from_slice(&self.key_id);
        raw.extend_from_slice(self.signing.verifying_key().as_bytes());
        STANDARD.encode(raw)
    }

    fn sign_prehashed(&self, data: &[u8], trusted_comment: &str) -> String {
        let digest = Blake2b512::digest(data);
        let sig = self.signing.sign(&digest);
        let mut sig_line = Vec::with_capacity(74);
        sig_line.extend_from_slice(b"ED");
        sig_line.extend_from_slice(&self.key_id);
        sig_line.extend_from_slice(&sig.to_bytes());

        let mut global_input = Vec::with_capacity(64 + trusted_comment.len());
        global_input.extend_from_slice(&sig.to_bytes());
        global_input.extend_from_slice(trusted_comment.as_bytes());
        let global_sig = self.signing.sign(&global_input);

        format!(
            "untrusted comment: test minisign signature\n{}\ntrusted comment: {}\n{}\n",
            STANDARD.encode(sig_line),
            trusted_comment,
            STANDARD.encode(global_sig.to_bytes())
        )
    }

    fn sign_legacy(&self, data: &[u8], trusted_comment: &str) -> String {
        let sig = self.signing.sign(data);
        let mut sig_line = Vec::with_capacity(74);
        sig_line.extend_from_slice(b"Ed");
        sig_line.extend_from_slice(&self.key_id);
        sig_line.extend_from_slice(&sig.to_bytes());

        let mut global_input = Vec::with_capacity(64 + trusted_comment.len());
        global_input.extend_from_slice(&sig.to_bytes());
        global_input.extend_from_slice(trusted_comment.as_bytes());
        let global_sig = self.signing.sign(&global_input);

        format!(
            "untrusted comment: test legacy minisign signature\n{}\ntrusted comment: {}\n{}\n",
            STANDARD.encode(sig_line),
            trusted_comment,
            STANDARD.encode(global_sig.to_bytes())
        )
    }
}

fn signed_bundle(
    kp: &TestKeypair,
    channel: UpdateChannel,
    version: &str,
    artifact: &[u8],
) -> (Vec<u8>, String, String) {
    let artifact_sig = kp.sign_prehashed(artifact, &format!("file:installer-{version}.msi"));
    let manifest = UpdateManifest {
        schema_version: UPDATE_MANIFEST_SCHEMA_VERSION,
        channel,
        version: version.to_string(),
        notes: format!("Release notes for {version}"),
        published_at: "2026-12-05T00:00:00Z".to_string(),
        artifact_url: format!("https://example.invalid/releases/installer-{version}.msi"),
        artifact_sha256: sha256_hex(artifact),
        artifact_minisig: artifact_sig.clone(),
    };
    let manifest_json = serde_json::to_vec(&manifest).expect("manifest json");
    let manifest_sig = kp.sign_prehashed(&manifest_json, &format!("channel:{channel:?}"));
    (manifest_json, manifest_sig, artifact_sig)
}

#[test]
fn embedded_channel_public_keys_parse_and_are_distinct() {
    assert_ne!(STABLE_PUBLIC_KEY, DEV_PUBLIC_KEY);
    assert_eq!(channel_public_key(UpdateChannel::Stable), STABLE_PUBLIC_KEY);
    assert_eq!(channel_public_key(UpdateChannel::Dev), DEV_PUBLIC_KEY);

    // Passing a bogus signature against each embedded key must fail with
    // signature failure, NOT InvalidPublicKey.
    for key in [STABLE_PUBLIC_KEY, DEV_PUBLIC_KEY] {
        let err = verify_minisign(key, b"payload", "not-a-signature").unwrap_err();
        assert_eq!(
            err,
            UpdateVerifyError::InvalidArtifactSignature,
            "embedded key failed to parse as valid minisign public key: {key}"
        );
    }
}

#[test]
fn valid_prehashed_and_legacy_minisign_signatures_verify() {
    let kp = TestKeypair::from_seed([0x11; 32], *b"TESTKEY1");
    let pk = kp.public_key_b64();
    let payload = b"hello signed release artifact";

    let prehashed = kp.sign_prehashed(payload, "timestamp:1700000000");
    assert_eq!(verify_minisign(&pk, payload, &prehashed), Ok(()));

    let legacy = kp.sign_legacy(payload, "timestamp:1700000000");
    assert_eq!(verify_minisign(&pk, payload, &legacy), Ok(()));

    let mut tampered = payload.to_vec();
    tampered[0] ^= 0x01;
    assert_eq!(
        verify_minisign(&pk, &tampered, &prehashed),
        Err(UpdateVerifyError::InvalidArtifactSignature)
    );
}

#[test]
fn valid_signed_newer_bundle_verifies_and_tampering_is_refused() {
    let stable_kp = TestKeypair::from_seed([0x22; 32], *b"STABLE01");
    let dev_kp = TestKeypair::from_seed([0x33; 32], *b"DEVKEY01");
    let artifact = b"MSI-BINARY-BYTES-v0.2.0";
    let (manifest_json, manifest_sig, artifact_sig) =
        signed_bundle(&stable_kp, UpdateChannel::Stable, "0.2.0", artifact);

    // Valid newer build passes.
    let verified = verify_install_bundle(
        &stable_kp.public_key_b64(),
        UpdateChannel::Stable,
        "0.1.0",
        "0.2.0",
        false,
        &manifest_json,
        &manifest_sig,
        artifact,
        Some(&artifact_sig),
    )
    .expect("valid upgrade bundle");
    assert_eq!(verified.version, "0.2.0");

    // Wrong channel public key (dev key checking stable manifest) is refused.
    assert_eq!(
        verify_install_bundle(
            &dev_kp.public_key_b64(),
            UpdateChannel::Stable,
            "0.1.0",
            "0.2.0",
            false,
            &manifest_json,
            &manifest_sig,
            artifact,
            Some(&artifact_sig),
        ),
        Err(UpdateVerifyError::InvalidManifestSignature)
    );

    // Tampered manifest bytes are refused.
    let mut bad_manifest = manifest_json.clone();
    bad_manifest[0] = b' ';
    assert_eq!(
        verify_manifest(
            &stable_kp.public_key_b64(),
            UpdateChannel::Stable,
            &bad_manifest,
            &manifest_sig
        ),
        Err(UpdateVerifyError::InvalidManifestSignature)
    );

    // Tampered artifact bytes are refused.
    let mut bad_artifact = artifact.to_vec();
    bad_artifact[5] ^= 0xff;
    assert_eq!(
        verify_install_bundle(
            &stable_kp.public_key_b64(),
            UpdateChannel::Stable,
            "0.1.0",
            "0.2.0",
            false,
            &manifest_json,
            &manifest_sig,
            &bad_artifact,
            Some(&artifact_sig),
        ),
        Err(UpdateVerifyError::ArtifactHashMismatch)
    );

    // Channel mismatch (manifest signed for dev, requested on stable) is refused.
    let (dev_manifest, dev_sig, dev_art_sig) =
        signed_bundle(&stable_kp, UpdateChannel::Dev, "0.2.0-dev.1", artifact);
    assert_eq!(
        verify_install_bundle(
            &stable_kp.public_key_b64(),
            UpdateChannel::Stable,
            "0.1.0",
            "0.2.0-dev.1",
            false,
            &dev_manifest,
            &dev_sig,
            artifact,
            Some(&dev_art_sig),
        ),
        Err(UpdateVerifyError::ChannelMismatch {
            expected: UpdateChannel::Stable,
            actual: UpdateChannel::Dev,
        })
    );
}

#[test]
fn downgrade_is_refused_unless_confirmed_and_same_version_is_up_to_date() {
    let kp = TestKeypair::from_seed([0x44; 32], *b"DOWNGR01");
    let artifact = b"MSI-BINARY-BYTES-v0.0.9";
    let (older_json, older_sig, older_art_sig) =
        signed_bundle(&kp, UpdateChannel::Stable, "0.0.9", artifact);
    let older_manifest = verify_manifest(
        &kp.public_key_b64(),
        UpdateChannel::Stable,
        &older_json,
        &older_sig,
    )
    .expect("older manifest");

    assert_eq!(
        decide_update("0.1.0", &older_manifest, false),
        Ok(UpdateDecision::DowngradeRequiresConfirmation {
            version: "0.0.9".to_string(),
            notes: "Release notes for 0.0.9".to_string(),
        })
    );
    assert_eq!(
        verify_install_bundle(
            &kp.public_key_b64(),
            UpdateChannel::Stable,
            "0.1.0",
            "0.0.9",
            false,
            &older_json,
            &older_sig,
            artifact,
            Some(&older_art_sig),
        ),
        Err(UpdateVerifyError::DowngradeRefused {
            current: "0.1.0".to_string(),
            target: "0.0.9".to_string(),
        })
    );

    // Explicit user-confirmed downgrade flag allows installing the signed older version.
    let confirmed = verify_install_bundle(
        &kp.public_key_b64(),
        UpdateChannel::Stable,
        "0.1.0",
        "0.0.9",
        true,
        &older_json,
        &older_sig,
        artifact,
        Some(&older_art_sig),
    )
    .expect("confirmed downgrade");
    assert_eq!(confirmed.version, "0.0.9");

    // Same version returns UpToDate.
    let (same_json, same_sig, same_art_sig) =
        signed_bundle(&kp, UpdateChannel::Stable, "0.1.0", artifact);
    assert_eq!(
        verify_install_bundle(
            &kp.public_key_b64(),
            UpdateChannel::Stable,
            "0.1.0",
            "0.1.0",
            false,
            &same_json,
            &same_sig,
            artifact,
            Some(&same_art_sig),
        ),
        Err(UpdateVerifyError::UpToDate)
    );
}

#[test]
fn manifest_urls_follow_channel_names() {
    let (stable_json, stable_sig) =
        manifest_urls("https://example.invalid/releases/", UpdateChannel::Stable);
    assert_eq!(
        stable_json,
        "https://example.invalid/releases/manifest-stable.json"
    );
    assert_eq!(
        stable_sig,
        "https://example.invalid/releases/manifest-stable.json.minisig"
    );

    let (dev_json, dev_sig) = manifest_urls("http://127.0.0.1:8080", UpdateChannel::Dev);
    assert_eq!(dev_json, "http://127.0.0.1:8080/manifest-dev.json");
    assert_eq!(dev_sig, "http://127.0.0.1:8080/manifest-dev.json.minisig");
}
