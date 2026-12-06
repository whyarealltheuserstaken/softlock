//! Seam 2 tests for the signed in-app updater against a local HTTP test server.
//!
//! Covers:
//! - A correctly signed newer build downloads from a local HTTP server and installs.
//! - A tampered manifest or tampered artifact is refused before install.
//! - `InstallUpdate` while `Locked` returns `Locked`.
//! - An older version is refused unless `confirm_downgrade` is set.
//! - Non-App roles (`LockClient`) are rejected with `Unauthorized`.

use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use blake2::{Blake2b512, Digest as _};
use ed25519_compact::{KeyPair, Seed};
use softlock_core::{
    LockSource, RequestKind, ResponseKind, Role, UPDATE_MANIFEST_SCHEMA_VERSION, UpdateChannel,
    UpdateManifest, manifest_urls, sha256_hex,
};
use softlock_service::{Authority, OsLock, ServicePlatform, ServiceUpdater, UpdateInstaller};

struct TestKeypair {
    key_id: [u8; 8],
    pair: KeyPair,
}

impl TestKeypair {
    fn from_seed(seed: [u8; 32], key_id: [u8; 8]) -> Self {
        Self {
            key_id,
            pair: KeyPair::from_seed(Seed::new(seed)),
        }
    }

    fn public_key_b64(&self) -> String {
        let mut raw = Vec::with_capacity(42);
        raw.extend_from_slice(b"Ed");
        raw.extend_from_slice(&self.key_id);
        raw.extend_from_slice(self.pair.pk.as_ref());
        STANDARD.encode(raw)
    }

    fn sign(&self, data: &[u8], comment: &str) -> String {
        let digest = Blake2b512::digest(data);
        let sig = self.pair.sk.sign(digest, None);
        let mut sig_line = Vec::with_capacity(74);
        sig_line.extend_from_slice(b"ED");
        sig_line.extend_from_slice(&self.key_id);
        sig_line.extend_from_slice(sig.as_ref());

        let mut global_input = Vec::with_capacity(64 + comment.len());
        global_input.extend_from_slice(sig.as_ref());
        global_input.extend_from_slice(comment.as_bytes());
        let global = self.pair.sk.sign(&global_input, None);

        format!(
            "untrusted comment: test minisign signature\n{}\ntrusted comment: {}\n{}\n",
            STANDARD.encode(sig_line),
            comment,
            STANDARD.encode(global.as_ref())
        )
    }
}

struct RecordingInstaller {
    installed: Mutex<Vec<(String, Vec<u8>)>>,
}

impl RecordingInstaller {
    fn new() -> Self {
        Self {
            installed: Mutex::new(Vec::new()),
        }
    }

    fn calls(&self) -> Vec<(String, Vec<u8>)> {
        self.installed.lock().unwrap().clone()
    }
}

impl UpdateInstaller for RecordingInstaller {
    fn install_verified(&self, version: &str, staged_msi: &Path) -> Result<(), String> {
        let bytes = fs::read(staged_msi).map_err(|e| e.to_string())?;
        self.installed
            .lock()
            .unwrap()
            .push((version.to_string(), bytes));
        Ok(())
    }
}

struct LocalHttpServer {
    base_url: String,
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl LocalHttpServer {
    fn from_listener(listener: TcpListener, routes: HashMap<String, Vec<u8>>) -> Self {
        listener.set_nonblocking(true).expect("nonblocking");
        let addr = listener.local_addr().expect("local addr");
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let handle = thread::spawn(move || {
            while !stop_flag.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        // BSD/macOS accepted sockets inherit O_NONBLOCK from the listener.
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                        let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                        let mut reader = BufReader::new(&stream);
                        let mut request_line = String::new();
                        if reader.read_line(&mut request_line).is_ok() {
                            // Drain remaining HTTP request headers so closing the socket
                            // sends FIN rather than RST on BSD/macOS.
                            let mut hdr = String::new();
                            while reader.read_line(&mut hdr).is_ok_and(|n| n > 0) {
                                if hdr == "\r\n" || hdr == "\n" {
                                    break;
                                }
                                hdr.clear();
                            }
                            let path = request_line.split_whitespace().nth(1).unwrap_or("/");
                            if let Some(body) = routes.get(path) {
                                let header = format!(
                                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                    body.len()
                                );
                                let _ = stream.write_all(header.as_bytes());
                                let _ = stream.write_all(body);
                            } else {
                                let _ = stream.write_all(
                                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                                );
                            }
                            let _ = stream.flush();
                            let _ = stream.shutdown(std::net::Shutdown::Write);
                        }
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            base_url: format!("http://127.0.0.1:{}", addr.port()),
            stop,
            handle: Some(handle),
        }
    }
}

impl Drop for LocalHttpServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn http_get(url: &str) -> Vec<u8> {
    let rest = url.strip_prefix("http://").expect("http url");
    let (host_port, path) = rest.split_once('/').expect("url path");
    let mut stream = TcpStream::connect(host_port).expect("connect local server");
    let req = format!("GET /{path} HTTP/1.1\r\nHost: {host_port}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).expect("write request");
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).expect("read response");
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("http header separator");
    assert!(
        std::str::from_utf8(&raw[..split])
            .unwrap()
            .starts_with("HTTP/1.1 200"),
        "unexpected status"
    );
    raw[split + 4..].to_vec()
}

fn temp_dir(label: &str) -> PathBuf {
    let mut dir = std::env::temp_dir();
    let unique = format!(
        "softlock-updater-seam2-{label}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    dir.push(unique);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

struct TestFixture {
    authority: Authority,
    installer: Arc<RecordingInstaller>,
    stable_kp: TestKeypair,
    dev_kp: TestKeypair,
    work_dir: PathBuf,
}

impl TestFixture {
    fn new(label: &str, current_version: &str) -> Self {
        let work_dir = temp_dir(label);
        let staging = work_dir.join("staging");
        let stable_kp = TestKeypair::from_seed([0x51; 32], *b"STBLTEST");
        let dev_kp = TestKeypair::from_seed([0x62; 32], *b"DEVTTEST");
        let installer = Arc::new(RecordingInstaller::new());
        let updater = ServiceUpdater::custom(
            current_version,
            stable_kp.public_key_b64(),
            dev_kp.public_key_b64(),
            staging,
            Arc::clone(&installer) as Arc<dyn UpdateInstaller>,
        );
        let authority =
            Authority::new(ServicePlatform::new(OsLock::Succeeds), true).with_updater(updater);
        Self {
            authority,
            installer,
            stable_kp,
            dev_kp,
            work_dir,
        }
    }

    fn stage_artifact(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.work_dir.join(name);
        fs::write(&path, bytes).expect("write staged download");
        path
    }
}

impl Drop for TestFixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.work_dir);
    }
}

fn serve_signed_release(
    kp: &TestKeypair,
    channel: UpdateChannel,
    version: &str,
    artifact: &[u8],
    tamper_manifest: bool,
    tamper_artifact: bool,
) -> LocalHttpServer {
    let artifact_name = format!("installer-{version}.msi");
    let artifact_sig = kp.sign(artifact, &format!("file:{artifact_name}"));
    let mut routes = HashMap::new();
    let served_artifact = if tamper_artifact {
        let mut bad = artifact.to_vec();
        bad[0] ^= 0x55;
        bad
    } else {
        artifact.to_vec()
    };
    routes.insert(format!("/{artifact_name}"), served_artifact);
    routes.insert(
        format!("/{artifact_name}.minisig"),
        artifact_sig.as_bytes().to_vec(),
    );

    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    let base_url = format!("http://127.0.0.1:{}", addr.port());

    let manifest = UpdateManifest {
        schema_version: UPDATE_MANIFEST_SCHEMA_VERSION,
        channel,
        version: version.to_string(),
        notes: format!("Changes in {version}"),
        published_at: "2026-12-05T00:00:00Z".to_string(),
        artifact_url: format!("{base_url}/{artifact_name}"),
        artifact_sha256: sha256_hex(artifact),
        artifact_minisig: artifact_sig,
    };
    let mut manifest_bytes = serde_json::to_vec(&manifest).expect("manifest json");
    let manifest_sig = kp.sign(&manifest_bytes, &format!("channel:{channel:?}"));
    if tamper_manifest {
        manifest_bytes.push(b' ');
    }
    let ch = softlock_core::channel_name(channel);
    routes.insert(format!("/manifest-{ch}.json"), manifest_bytes);
    routes.insert(
        format!("/manifest-{ch}.json.minisig"),
        manifest_sig.into_bytes(),
    );

    LocalHttpServer::from_listener(listener, routes)
}

fn download_from_server(
    fixture: &TestFixture,
    server: &LocalHttpServer,
    channel: UpdateChannel,
) -> (String, String, PathBuf, String) {
    let (manifest_url, manifest_sig_url) = manifest_urls(&server.base_url, channel);
    let manifest_bytes = http_get(&manifest_url);
    let manifest_json = String::from_utf8(manifest_bytes).expect("utf8 manifest");
    let manifest_sig = String::from_utf8(http_get(&manifest_sig_url)).expect("utf8 manifest sig");
    let parsed: UpdateManifest = serde_json::from_str(&manifest_json).expect("manifest json");
    let artifact_bytes = http_get(&parsed.artifact_url);
    let artifact_sig =
        String::from_utf8(http_get(&format!("{}.minisig", parsed.artifact_url))).expect("sig");
    let artifact_path = fixture.stage_artifact("download.msi", &artifact_bytes);
    (manifest_json, manifest_sig, artifact_path, artifact_sig)
}

#[test]
fn signed_newer_build_installs_and_tampered_manifest_or_artifact_is_refused() {
    let mut fixture = TestFixture::new("valid-and-tampered", "0.1.0");
    let payload = b"FAKE-MSI-BYTES-0.2.0-AUTHENTIC";

    // 1. Tampered manifest is refused.
    let bad_manifest_srv = serve_signed_release(
        &fixture.stable_kp,
        UpdateChannel::Stable,
        "0.2.0",
        payload,
        true,
        false,
    );
    let (m_json, m_sig, a_path, a_sig) =
        download_from_server(&fixture, &bad_manifest_srv, UpdateChannel::Stable);
    let resp = fixture.authority.handle_public(
        Role::App,
        RequestKind::InstallUpdate {
            version: "0.2.0".to_string(),
            confirm_downgrade: false,
            manifest_json: Some(m_json),
            manifest_sig: Some(m_sig),
            artifact_path: Some(a_path.to_string_lossy().into_owned()),
            artifact_sig: Some(a_sig),
        },
    );
    assert!(matches!(resp, ResponseKind::Invalid { .. }), "{resp:?}");
    assert!(fixture.installer.calls().is_empty());

    // 2. Tampered artifact is refused.
    let bad_artifact_srv = serve_signed_release(
        &fixture.stable_kp,
        UpdateChannel::Stable,
        "0.2.0",
        payload,
        false,
        true,
    );
    let (m_json, m_sig, a_path, a_sig) =
        download_from_server(&fixture, &bad_artifact_srv, UpdateChannel::Stable);
    let resp = fixture.authority.handle_public(
        Role::App,
        RequestKind::InstallUpdate {
            version: "0.2.0".to_string(),
            confirm_downgrade: false,
            manifest_json: Some(m_json),
            manifest_sig: Some(m_sig),
            artifact_path: Some(a_path.to_string_lossy().into_owned()),
            artifact_sig: Some(a_sig),
        },
    );
    assert!(matches!(resp, ResponseKind::Invalid { .. }), "{resp:?}");
    assert!(fixture.installer.calls().is_empty());

    // 3. Dev-key signature served on stable channel is refused.
    let wrong_key_srv = serve_signed_release(
        &fixture.dev_kp,
        UpdateChannel::Stable,
        "0.2.0",
        payload,
        false,
        false,
    );
    let (m_json, m_sig, a_path, a_sig) =
        download_from_server(&fixture, &wrong_key_srv, UpdateChannel::Stable);
    let resp = fixture.authority.handle_public(
        Role::App,
        RequestKind::InstallUpdate {
            version: "0.2.0".to_string(),
            confirm_downgrade: false,
            manifest_json: Some(m_json),
            manifest_sig: Some(m_sig),
            artifact_path: Some(a_path.to_string_lossy().into_owned()),
            artifact_sig: Some(a_sig),
        },
    );
    assert!(matches!(resp, ResponseKind::Invalid { .. }), "{resp:?}");
    assert!(fixture.installer.calls().is_empty());

    // 4. Valid signed newer build installs.
    let good_srv = serve_signed_release(
        &fixture.stable_kp,
        UpdateChannel::Stable,
        "0.2.0",
        payload,
        false,
        false,
    );
    let (m_json, m_sig, a_path, a_sig) =
        download_from_server(&fixture, &good_srv, UpdateChannel::Stable);
    let resp = fixture.authority.handle_public(
        Role::App,
        RequestKind::InstallUpdate {
            version: "0.2.0".to_string(),
            confirm_downgrade: false,
            manifest_json: Some(m_json),
            manifest_sig: Some(m_sig),
            artifact_path: Some(a_path.to_string_lossy().into_owned()),
            artifact_sig: Some(a_sig),
        },
    );
    assert_eq!(resp, ResponseKind::Installing);
    assert_eq!(
        fixture.installer.calls(),
        vec![("0.2.0".to_string(), payload.to_vec())]
    );
}

#[test]
fn install_update_while_locked_returns_locked() {
    let mut fixture = TestFixture::new("locked", "0.1.0");
    let payload = b"FAKE-MSI-BYTES-0.2.0";
    let srv = serve_signed_release(
        &fixture.stable_kp,
        UpdateChannel::Stable,
        "0.2.0",
        payload,
        false,
        false,
    );
    let (m_json, m_sig, a_path, a_sig) =
        download_from_server(&fixture, &srv, UpdateChannel::Stable);

    let locked = fixture.authority.handle_public(
        Role::App,
        RequestKind::Lock {
            source: LockSource::App,
            note: None,
        },
    );
    assert_eq!(locked, ResponseKind::Accepted);

    let resp = fixture.authority.handle_public(
        Role::App,
        RequestKind::InstallUpdate {
            version: "0.2.0".to_string(),
            confirm_downgrade: false,
            manifest_json: Some(m_json),
            manifest_sig: Some(m_sig),
            artifact_path: Some(a_path.to_string_lossy().into_owned()),
            artifact_sig: Some(a_sig),
        },
    );
    assert_eq!(resp, ResponseKind::Locked);
    assert!(fixture.installer.calls().is_empty());

    let check = fixture
        .authority
        .handle_public(Role::App, RequestKind::CheckUpdate);
    assert_eq!(check, ResponseKind::Locked);
}

#[test]
fn older_version_is_refused_unless_confirmed_downgrade_flag_is_set() {
    let mut fixture = TestFixture::new("downgrade", "0.2.0");
    let payload = b"FAKE-MSI-BYTES-0.1.0-OLDER";
    let srv = serve_signed_release(
        &fixture.stable_kp,
        UpdateChannel::Stable,
        "0.1.0",
        payload,
        false,
        false,
    );
    let (m_json, m_sig, a_path, a_sig) =
        download_from_server(&fixture, &srv, UpdateChannel::Stable);

    // Without confirmation flag -> refused.
    let refused = fixture.authority.handle_public(
        Role::App,
        RequestKind::InstallUpdate {
            version: "0.1.0".to_string(),
            confirm_downgrade: false,
            manifest_json: Some(m_json.clone()),
            manifest_sig: Some(m_sig.clone()),
            artifact_path: Some(a_path.to_string_lossy().into_owned()),
            artifact_sig: Some(a_sig.clone()),
        },
    );
    assert!(
        matches!(refused, ResponseKind::Invalid { .. }),
        "{refused:?}"
    );
    assert!(fixture.installer.calls().is_empty());

    // With explicit user-confirmed downgrade flag -> installs.
    let confirmed = fixture.authority.handle_public(
        Role::App,
        RequestKind::InstallUpdate {
            version: "0.1.0".to_string(),
            confirm_downgrade: true,
            manifest_json: Some(m_json),
            manifest_sig: Some(m_sig),
            artifact_path: Some(a_path.to_string_lossy().into_owned()),
            artifact_sig: Some(a_sig),
        },
    );
    assert_eq!(confirmed, ResponseKind::Installing);
    assert_eq!(
        fixture.installer.calls(),
        vec![("0.1.0".to_string(), payload.to_vec())]
    );
}

#[test]
fn non_app_role_is_unauthorized_for_update_requests() {
    let mut fixture = TestFixture::new("role", "0.1.0");
    assert_eq!(
        fixture
            .authority
            .handle_public(Role::LockClient, RequestKind::CheckUpdate),
        ResponseKind::Unauthorized
    );
    assert_eq!(
        fixture.authority.handle_public(
            Role::LockClient,
            RequestKind::InstallUpdate {
                version: "0.2.0".to_string(),
                confirm_downgrade: false,
                manifest_json: None,
                manifest_sig: None,
                artifact_path: None,
                artifact_sig: None,
            }
        ),
        ResponseKind::Unauthorized
    );
}
