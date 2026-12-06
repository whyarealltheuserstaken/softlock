//! Seam 3 diagnostics ZIP verification (Issue #30):
//! Produces a real diagnostics ZIP on disk, verifies it opens cleanly with the
//! ZIP parser (and PowerShell Expand-Archive on Windows), and scans every byte
//! to prove zero PIN data, secrets, typed text, or window titles leak.

use softlock_core::{build_diagnostics_zip, read_stored_zip_entries};

#[test]
fn diagnostics_zip_redacts_pin_secrets_typed_text_and_window_titles() {
    let secret_pin = "847291";
    let secret_hash = "$argon2id$v=19$m=65536,t=3,p=1$c2FsdHNhbHQ$aGFzaGhhc2g";
    let secret_token = "tok-super-secret-999";
    let secret_typed = "my-typed-keystrokes";
    let secret_title = "Confidential-Payroll-Spreadsheet.xlsx";

    let raw_config = format!(
        "schema_version = 1\n\
         [lock]\n\
         hotkey = \"Ctrl+Alt+Shift+L\"\n\
         message = \"{secret_title}\"\n\
         [unlock]\n\
         methods = [\"windows_hello\"]\n\
         softlock_pin_enabled = true\n\
         pin_hash = \"{secret_hash}\"\n\
         pin = \"{secret_pin}\"\n"
    );
    let raw_log = format!(
        "2026-12-06T20:00:00Z event=lock source=App\n\
         2026-12-06T20:00:01Z event=attempt pin={secret_pin} token={secret_token}\n\
         2026-12-06T20:00:02Z event=hash value={secret_hash}\n\
         2026-12-06T20:00:03Z event=input typed={secret_typed} window_title={secret_title}\n\
         2026-12-06T20:00:04Z event=unlock method=windows_hello\n"
    );

    let zip_bytes = build_diagnostics_zip(env!("CARGO_PKG_VERSION"), &raw_config, &raw_log);
    assert!(
        zip_bytes.starts_with(b"PK\x03\x04"),
        "must start with PKZIP header"
    );

    // Verify full ZIP structure and CRC-32 checksums
    let entries = read_stored_zip_entries(&zip_bytes).expect("valid diagnostics ZIP");
    let names: Vec<&str> = entries.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        vec!["version.txt", "config.redacted.toml", "service.log"]
    );

    // Scan raw ZIP bytes AND every extracted entry for forbidden data
    let forbidden = [
        secret_pin,
        secret_hash,
        "$argon2",
        secret_token,
        secret_typed,
        secret_title,
    ];
    let raw_zip_lossy = String::from_utf8_lossy(&zip_bytes);
    for needle in forbidden {
        assert!(
            !raw_zip_lossy.contains(needle),
            "raw ZIP leaked forbidden string: {needle}"
        );
    }
    for (name, data) in &entries {
        let text = std::str::from_utf8(data).expect("utf-8 entry");
        for needle in forbidden {
            assert!(
                !text.contains(needle),
                "entry {name} leaked forbidden string: {needle}"
            );
        }
    }

    // Safe operational lines remain intact
    let version_text = std::str::from_utf8(&entries[0].1).unwrap();
    assert!(version_text.contains(env!("CARGO_PKG_VERSION")));
    let log_text = std::str::from_utf8(&entries[2].1).unwrap();
    assert!(log_text.contains("event=lock source=App"));
    assert!(log_text.contains("event=unlock method=windows_hello"));

    // Write to a temporary file and verify OS-level unzip on Windows
    #[cfg(windows)]
    {
        let dir = std::env::temp_dir().join(format!("softlock-diag-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let zip_path = dir.join("diagnostics.zip");
        let out_dir = dir.join("out");
        std::fs::write(&zip_path, &zip_bytes).expect("write zip");

        let status = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-Command",
                &format!(
                    "Expand-Archive -Path '{}' -DestinationPath '{}' -Force",
                    zip_path.display(),
                    out_dir.display()
                ),
            ])
            .status()
            .expect("Expand-Archive");
        assert!(
            status.success(),
            "Windows Expand-Archive must extract our ZIP"
        );
        assert!(out_dir.join("version.txt").is_file());
        assert!(out_dir.join("config.redacted.toml").is_file());
        assert!(out_dir.join("service.log").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
