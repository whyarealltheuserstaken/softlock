//! Diagnostics export: redacts config, sanitizes logs, and packages them into
//! a standard uncompressed ZIP archive with zero extra crate dependencies.

/// Redacts any PIN hashes, secrets, tokens, or lock-screen notes from a TOML
/// config string before exporting diagnostics.
pub fn redact_config_toml(raw_toml: &str) -> String {
    let mut out = String::new();
    for line in raw_toml.lines() {
        let lower = line.trim().to_ascii_lowercase();
        if lower.contains("pin_hash")
            || lower.contains("$argon2")
            || lower.starts_with("pin ")
            || lower.starts_with("pin=")
            || lower.starts_with("password")
            || lower.starts_with("secret")
            || lower.starts_with("token")
        {
            continue;
        }
        if lower.starts_with("message ") || lower.starts_with("message=") {
            out.push_str("message = \"[redacted]\"\n");
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

const REDACTED_LOG_KEYS: &[&str] = &[
    "pin=",
    "pin_hash=",
    "password=",
    "secret=",
    "token=",
    "nonce=",
    "typed=",
    "keystroke=",
    "text=",
    "note=",
    "window_title=",
    "foreground_title=",
    "title=",
];

/// Sanitizes service logs so no secrets, PIN data, typed text, or window titles
/// can ever appear in exported diagnostics.
pub fn sanitize_service_log(raw_log: &str) -> String {
    let mut out = String::new();
    for line in raw_log.lines() {
        let lower = line.to_ascii_lowercase();
        if lower.contains("$argon2") {
            out.push_str("[redacted-secret-line]\n");
            continue;
        }
        let mut sanitized_tokens = Vec::new();
        for token in line.split_whitespace() {
            let tok_lower = token.to_ascii_lowercase();
            if let Some(key) = REDACTED_LOG_KEYS
                .iter()
                .find(|prefix| tok_lower.starts_with(**prefix))
            {
                sanitized_tokens.push(format!("{key}[redacted]"));
            } else {
                sanitized_tokens.push(token.to_string());
            }
        }
        out.push_str(&sanitized_tokens.join(" "));
        out.push('\n');
    }
    out
}

/// Builds a standard ZIP archive containing `version.txt`, `config.redacted.toml`,
/// and `service.log`. Uses method 0 (stored) with IEEE CRC-32 checksums.
pub fn build_diagnostics_zip(version: &str, config_toml: &str, raw_log: &str) -> Vec<u8> {
    let version_body = format!("version={version}\n");
    let config_body = redact_config_toml(config_toml);
    let log_body = sanitize_service_log(raw_log);

    let entries: [(&str, &[u8]); 3] = [
        ("version.txt", version_body.as_bytes()),
        ("config.redacted.toml", config_body.as_bytes()),
        ("service.log", log_body.as_bytes()),
    ];

    build_stored_zip(&entries)
}

/// Writes a valid PKZIP 2.0 archive using stored (method 0) entries.
pub fn build_stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();

    for (name, data) in entries {
        let name_bytes = name.as_bytes();
        let crc = crc32_ieee(data);
        let size = u32::try_from(data.len()).unwrap_or(u32::MAX);
        let name_len = u16::try_from(name_bytes.len()).unwrap_or(u16::MAX);
        let local_offset = u32::try_from(out.len()).unwrap_or(u32::MAX);

        // Local file header (30 bytes + filename + data)
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes()); // signature
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed (2.0)
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&0u16.to_le_bytes()); // method: stored
        out.extend_from_slice(&0u16.to_le_bytes()); // mod time
        out.extend_from_slice(&0u16.to_le_bytes()); // mod date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes()); // compressed size
        out.extend_from_slice(&size.to_le_bytes()); // uncompressed size
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);

        // Central directory header (46 bytes + filename)
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes()); // signature
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0u16.to_le_bytes()); // flags
        central.extend_from_slice(&0u16.to_le_bytes()); // method: stored
        central.extend_from_slice(&0u16.to_le_bytes()); // mod time
        central.extend_from_slice(&0u16.to_le_bytes()); // mod date
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&name_len.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra len
        central.extend_from_slice(&0u16.to_le_bytes()); // comment len
        central.extend_from_slice(&0u16.to_le_bytes()); // disk number
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central.extend_from_slice(&local_offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }

    let cd_offset = u32::try_from(out.len()).unwrap_or(u32::MAX);
    let cd_size = u32::try_from(central.len()).unwrap_or(u32::MAX);
    let count = u16::try_from(entries.len()).unwrap_or(u16::MAX);

    out.extend_from_slice(&central);

    // End of central directory record (22 bytes)
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes()); // signature
    out.extend_from_slice(&0u16.to_le_bytes()); // disk number
    out.extend_from_slice(&0u16.to_le_bytes()); // cd start disk
    out.extend_from_slice(&count.to_le_bytes()); // entries on disk
    out.extend_from_slice(&count.to_le_bytes()); // total entries
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comment len

    out
}

/// Reads stored entries back from a ZIP archive produced by [`build_stored_zip`].
pub fn read_stored_zip_entries(zip: &[u8]) -> Result<Vec<(String, Vec<u8>)>, &'static str> {
    let mut pos = 0usize;
    let mut entries = Vec::new();
    while pos + 4 <= zip.len() {
        let sig = u32::from_le_bytes(zip[pos..pos + 4].try_into().map_err(|_| "short sig")?);
        if sig == 0x0201_4b50 || sig == 0x0605_4b50 {
            break;
        }
        if sig != 0x0403_4b50 || pos + 30 > zip.len() {
            return Err("invalid local file header");
        }
        let crc = u32::from_le_bytes(zip[pos + 14..pos + 18].try_into().unwrap());
        let size = u32::from_le_bytes(zip[pos + 18..pos + 22].try_into().unwrap()) as usize;
        let name_len = u16::from_le_bytes(zip[pos + 26..pos + 28].try_into().unwrap()) as usize;
        let extra_len = u16::from_le_bytes(zip[pos + 28..pos + 30].try_into().unwrap()) as usize;
        let name_start = pos + 30;
        let data_start = name_start + name_len + extra_len;
        let data_end = data_start + size;
        if data_end > zip.len() {
            return Err("truncated zip entry");
        }
        let name = std::str::from_utf8(&zip[name_start..name_start + name_len])
            .map_err(|_| "non-utf8 entry name")?
            .to_string();
        let data = zip[data_start..data_end].to_vec();
        if crc32_ieee(&data) != crc {
            return Err("crc32 mismatch");
        }
        entries.push((name, data));
        pos = data_end;
    }
    Ok(entries)
}

fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320u32 & mask);
        }
    }
    !crc
}
