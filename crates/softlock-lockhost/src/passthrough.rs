//! Credential passthrough policy for Windows Hello (`CredentialUIBroker.exe` /
//! `CredDialogHost.exe`). Pure decision logic with zero OS calls so Seam 1
//! tests cover every rule on every platform.

/// Hard ceiling for one credential passthrough window (60 seconds).
pub const PASSTHROUGH_MAX_MS: u64 = 60_000;

const VK_TAB: u16 = 0x09;
const VK_ESCAPE: u16 = 0x1B;
const VK_LWIN: u16 = 0x5B;
const VK_RWIN: u16 = 0x5C;
const VK_F4: u16 = 0x73;

/// System navigation / escape chords that are ALWAYS swallowed during
/// credential passthrough: Win, Alt+Tab, Alt+Esc, Alt+F4, Ctrl+Esc,
/// Ctrl+Shift+Esc.
pub fn is_system_chord(vk: u16, ctrl: bool, alt: bool, shift: bool) -> bool {
    let _ = shift;
    if vk == VK_LWIN || vk == VK_RWIN {
        return true;
    }
    if alt && (vk == VK_TAB || vk == VK_ESCAPE || vk == VK_F4) {
        return true;
    }
    if ctrl && vk == VK_ESCAPE {
        return true;
    }
    false
}

/// True when `image_path` is one of Windows' system credential UI binaries
/// directly under `<system_root>\System32`.
pub fn is_trusted_credential_ui_path(image_path: &str, system_root: &str) -> bool {
    let root = system_root.trim_end_matches(['\\', '/']);
    if root.is_empty() {
        return false;
    }
    let broker = format!("{root}\\System32\\CredentialUIBroker.exe");
    let host = format!("{root}\\System32\\CredDialogHost.exe");
    image_path.eq_ignore_ascii_case(&broker) || image_path.eq_ignore_ascii_case(&host)
}

/// True when `(x, y)` lies inside `[left, right) x [top, bottom)`.
pub fn point_in_rect(x: i32, y: i32, left: i32, top: i32, right: i32, bottom: i32) -> bool {
    right > left && bottom > top && x >= left && x < right && y >= top && y < bottom
}

/// Whether one physical key event may pass through to the foreground trusted
/// credential UI window.
pub fn passthrough_allows_key(
    active: bool,
    trusted_foreground: bool,
    expired: bool,
    vk: u16,
    ctrl: bool,
    alt: bool,
    shift: bool,
) -> bool {
    if !active || !trusted_foreground || expired {
        return false;
    }
    !is_system_chord(vk, ctrl, alt, shift)
}

/// Whether one physical mouse event at `(x, y)` may pass through to the
/// foreground trusted credential UI window (strictly inside its bounds).
pub fn passthrough_allows_mouse(
    active: bool,
    trusted_foreground: bool,
    expired: bool,
    x: i32,
    y: i32,
    rect: Option<(i32, i32, i32, i32)>,
) -> bool {
    if !active || !trusted_foreground || expired {
        return false;
    }
    let Some((left, top, right, bottom)) = rect else {
        return false;
    };
    point_in_rect(x, y, left, top, right, bottom)
}

#[cfg(test)]
mod tests {
    use super::{
        PASSTHROUGH_MAX_MS, is_system_chord, is_trusted_credential_ui_path, passthrough_allows_key,
        passthrough_allows_mouse, point_in_rect,
    };

    #[test]
    fn system_chords_are_always_swallowed_even_during_active_passthrough() {
        assert_eq!(PASSTHROUGH_MAX_MS, 60_000);
        // Win keys
        assert!(is_system_chord(0x5B, false, false, false));
        assert!(is_system_chord(0x5C, false, false, false));
        // Alt+Tab, Alt+Esc, Alt+F4
        assert!(is_system_chord(0x09, false, true, false));
        assert!(is_system_chord(0x1B, false, true, false));
        assert!(is_system_chord(0x73, false, true, false));
        // Ctrl+Esc, Ctrl+Shift+Esc
        assert!(is_system_chord(0x1B, true, false, false));
        assert!(is_system_chord(0x1B, true, false, true));

        // Regular PIN digit and Enter pass while active + trusted + not expired
        assert!(passthrough_allows_key(
            true,
            true,
            false,
            b'5' as u16,
            false,
            false,
            false
        ));
        assert!(passthrough_allows_key(
            true, true, false, 0x0D, false, false, false
        ));
        // System chords never pass
        assert!(!passthrough_allows_key(
            true, true, false, 0x5B, false, false, false
        ));
        assert!(!passthrough_allows_key(
            true, true, false, 0x09, false, true, false
        ));
        // Untrusted foreground or expired passthrough never passes
        assert!(!passthrough_allows_key(
            true,
            false,
            false,
            b'5' as u16,
            false,
            false,
            false
        ));
        assert!(!passthrough_allows_key(
            true,
            true,
            true,
            b'5' as u16,
            false,
            false,
            false
        ));
    }

    #[test]
    fn mouse_passthrough_is_confined_strictly_to_the_trusted_dialog_rect() {
        let rect = Some((100, 100, 500, 400));
        assert!(point_in_rect(250, 250, 100, 100, 500, 400));
        assert!(!point_in_rect(50, 250, 100, 100, 500, 400));
        assert!(passthrough_allows_mouse(true, true, false, 250, 250, rect));
        assert!(!passthrough_allows_mouse(true, true, false, 50, 250, rect));
        assert!(!passthrough_allows_mouse(
            true, false, false, 250, 250, rect
        ));
        assert!(!passthrough_allows_mouse(true, true, true, 250, 250, rect));
    }

    #[test]
    fn trusted_credential_ui_paths_only_allow_system32_binaries() {
        assert!(is_trusted_credential_ui_path(
            r"C:\Windows\System32\CredentialUIBroker.exe",
            r"C:\Windows"
        ));
        assert!(is_trusted_credential_ui_path(
            r"c:\windows\system32\creddialoghost.exe",
            r"C:\Windows\"
        ));
        assert!(!is_trusted_credential_ui_path(
            r"C:\Users\henry\CredentialUIBroker.exe",
            r"C:\Windows"
        ));
        assert!(!is_trusted_credential_ui_path(
            r"C:\Windows\System32\notepad.exe",
            r"C:\Windows"
        ));
    }
}
