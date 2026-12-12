//! One topmost, click-through, capture-excluded window per monitor.
//! Drawn with GDI so a layered window stays opaque. Direct2D hwnd targets
//! do not compose with `WS_EX_LAYERED`; the look ticket can revisit that.

use std::sync::OnceLock;

use softlock_core::{DisplayMode, LockScreenLook, PRODUCT_DISPLAY_NAME};
use windows::Win32::Foundation::HINSTANCE;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DT_CENTER, DT_NOPREFIX, DT_WORDBREAK, DeleteObject, DrawTextW,
    EndPaint, EnumDisplayMonitors, FillRect, GetStockObject, HBRUSH, HDC, HGDIOBJ, HMONITOR,
    InvalidateRect, NULL_BRUSH, PAINTSTRUCT, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
    UpdateWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW,
    GetSystemMetrics, HWND_TOPMOST, IDC_ARROW, KillTimer, LWA_ALPHA, LWA_COLORKEY, LoadCursorW,
    MA_NOACTIVATE, MSG, PostQuitMessage, RegisterClassExW, SM_CXSCREEN, SM_CYSCREEN, SW_SHOW,
    SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
    SetLayeredWindowAttributes, SetTimer, SetWindowDisplayAffinity, SetWindowPos, SetWindowTextW,
    ShowWindow, TranslateMessage, WDA_EXCLUDEFROMCAPTURE, WINDOWPOS, WM_CLOSE, WM_DESTROY,
    WM_DISPLAYCHANGE, WM_ERASEBKGND, WM_KEYDOWN, WM_MOUSEACTIVATE, WM_PAINT, WM_TIMER,
    WM_WINDOWPOSCHANGED, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
};
use windows::core::{BOOL, PCWSTR, w};

use super::session::{OVERLAY_MARKER, Shared};

const CLASS_NAME: PCWSTR = w!("softlock_overlay");
const PREVIEW_CLASS_NAME: PCWSTR = w!("softlock_preview");
const PREVIEW_TIMER_ID: usize = 1;

static LOCK_LOOK: std::sync::Mutex<LockScreenLook> = std::sync::Mutex::new(LockScreenLook {
    display: DisplayMode::Opaque,
    message: None,
    show_clock: true,
});

static PREVIEW_LOOK: std::sync::Mutex<LockScreenLook> = std::sync::Mutex::new(LockScreenLook {
    display: DisplayMode::Opaque,
    message: None,
    show_clock: true,
});

pub fn dimmed_alpha(percent: u8) -> u8 {
    ((u16::from(percent.clamp(10, 90)) * 255 + 50) / 100) as u8
}

fn sanitize_look(mut look: LockScreenLook) -> LockScreenLook {
    if let DisplayMode::Dimmed { percent } = look.display {
        look.display = DisplayMode::Dimmed {
            percent: percent.clamp(10, 90),
        };
    }
    look.message = look.message.filter(|message| {
        !message.is_empty()
            && message.chars().count() <= 200
            && !message.chars().any(|c| c.is_control())
    });
    look
}

pub(crate) fn set_look(look: LockScreenLook) {
    let mut slot = LOCK_LOOK
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    *slot = sanitize_look(look);
}

fn current_look() -> LockScreenLook {
    LOCK_LOOK
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone()
}

/// Test-only hook allowing Seam 3 display-mode tests to capture the overlay's
/// composited opacity. Not compiled without `simulated-physical`, and scanned
/// out of all release builds by `release_binary.rs`.
#[cfg(feature = "simulated-physical")]
fn capture_exclusion_disabled_for_test() -> bool {
    std::env::var("SOFTLOCK_TEST_DISABLE_CAPTURE_EXCLUSION")
        .ok()
        .is_some_and(|value| value == "1" || value.eq_ignore_ascii_case("true"))
}

#[cfg(not(feature = "simulated-physical"))]
fn capture_exclusion_disabled_for_test() -> bool {
    false
}

/// Shows one window per current monitor. Also the rebuild after a display
/// change: the new set is built and shown before any old window is
/// destroyed, so no moment has the desktop uncovered. If the new set cannot
/// be built, the old windows stay up and the caller reports the guard down.
pub(crate) fn create(shared: &Shared) -> Result<(), ()> {
    let created = build_windows()?;
    let old = install(shared, created);
    destroy_handles(&old);
    Ok(())
}

fn build_windows() -> Result<Vec<isize>, ()> {
    register_class()?;
    let monitors = monitor_rects();
    if monitors.is_empty() {
        return Err(());
    }
    let mut created = Vec::with_capacity(monitors.len());
    for rect in monitors {
        let hwnd = match create_one(rect) {
            Ok(hwnd) => hwnd,
            Err(()) => {
                destroy_handles(&created);
                return Err(());
            }
        };
        if !capture_exclusion_disabled_for_test()
            && unsafe { SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) }.is_err()
        {
            destroy_handles(&created);
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            return Err(());
        }
        created.push(hwnd.0 as isize);
    }
    Ok(created)
}

/// Publishes `created` as the overlay and returns the windows it replaced.
fn install(shared: &Shared, created: Vec<isize>) -> Vec<isize> {
    let count = created.len() as u32;
    let old = std::mem::replace(
        &mut *shared
            .windows
            .lock()
            .unwrap_or_else(|poison| poison.into_inner()),
        created,
    );
    shared
        .monitors
        .store(count, std::sync::atomic::Ordering::Release);
    shared
        .capture_excluded
        .store(true, std::sync::atomic::Ordering::Release);
    shared
        .topmost
        .store(true, std::sync::atomic::Ordering::Release);
    old
}

pub(crate) fn destroy(shared: &Shared) {
    let handles = std::mem::take(
        &mut *shared
            .windows
            .lock()
            .unwrap_or_else(|poison| poison.into_inner()),
    );
    destroy_handles(&handles);
    shared
        .monitors
        .store(0, std::sync::atomic::Ordering::Release);
    shared
        .capture_excluded
        .store(false, std::sync::atomic::Ordering::Release);
    shared
        .topmost
        .store(false, std::sync::atomic::Ordering::Release);
}

pub(crate) fn invalidate(shared: &Shared) {
    let title = status_title(shared);
    let windows = shared
        .windows
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    for hwnd in windows.iter().copied() {
        unsafe {
            let _ = SetWindowTextW(hwnd_from(hwnd), PCWSTR(title.as_ptr()));
            let _ = InvalidateRect(Some(hwnd_from(hwnd)), None, true);
        }
    }
}

fn status_title(shared: &Shared) -> Vec<u16> {
    let exhausted = shared
        .password_exhausted
        .load(std::sync::atomic::Ordering::Acquire);
    let pin = shared.offer_pin.load(std::sync::atomic::Ordering::Acquire);
    let text = if exhausted && pin {
        "Password unavailable. Enter PIN"
    } else if exhausted {
        "Password unavailable"
    } else {
        PRODUCT_DISPLAY_NAME
    };
    let mut units: Vec<u16> = text.encode_utf16().collect();
    units.push(0);
    units
}

pub(crate) fn minute_now() -> u16 {
    unsafe { GetLocalTime().wMinute }
}

fn destroy_handles(handles: &[isize]) {
    for hwnd in handles {
        unsafe {
            let _ = DestroyWindow(hwnd_from(*hwnd));
        }
    }
}

fn create_one(rect: RECT) -> Result<HWND, ()> {
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    if width <= 0 || height <= 0 {
        return Err(());
    }
    let mut title = utf16(PRODUCT_DISPLAY_NAME);
    title.push(0);
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            CLASS_NAME,
            PCWSTR(title.as_ptr()),
            WS_POPUP | WS_VISIBLE,
            rect.left,
            rect.top,
            width,
            height,
            None,
            None,
            Some(instance()),
            None,
        )
        .map_err(|_| ())?
    };
    let look = current_look();
    unsafe {
        apply_display_mode(hwnd, look.display);
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            rect.left,
            rect.top,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = InvalidateRect(Some(hwnd), None, true);
        let _ = UpdateWindow(hwnd);
    }
    Ok(hwnd)
}

unsafe fn apply_display_mode(hwnd: HWND, display: DisplayMode) {
    unsafe {
        match display {
            DisplayMode::Opaque => {
                let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
            }
            DisplayMode::Dimmed { percent } => {
                let _ =
                    SetLayeredWindowAttributes(hwnd, COLORREF(0), dimmed_alpha(percent), LWA_ALPHA);
            }
            DisplayMode::Transparent => {
                let _ = SetLayeredWindowAttributes(hwnd, marker_color(), 255, LWA_COLORKEY);
            }
        }
    }
}

fn monitor_rects() -> Vec<RECT> {
    let mut rects = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(monitor_proc),
            LPARAM(&mut rects as *mut Vec<RECT> as isize),
        );
    }
    rects
}

unsafe extern "system" fn monitor_proc(
    _monitor: HMONITOR,
    _hdc: HDC,
    rect: *mut RECT,
    data: LPARAM,
) -> BOOL {
    unsafe {
        if let Some(rect) = rect.as_ref() {
            let list = &mut *(data.0 as *mut Vec<RECT>);
            list.push(*rect);
        }
    }
    BOOL(1)
}

fn register_class() -> Result<(), ()> {
    static CLASS: OnceLock<Result<(), ()>> = OnceLock::new();
    *CLASS.get_or_init(|| {
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance(),
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default(),
            hbrBackground: HBRUSH(unsafe { GetStockObject(NULL_BRUSH) }.0),
            lpszClassName: CLASS_NAME,
            ..WNDCLASSEXW::default()
        };
        let atom = unsafe { RegisterClassExW(&class) };
        if atom == 0 { Err(()) } else { Ok(()) }
    })
}

fn instance() -> HINSTANCE {
    let module = unsafe { GetModuleHandleW(PCWSTR::null()) }.unwrap_or_default();
    HINSTANCE(module.0)
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match message {
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_ERASEBKGND => {
                fill(hwnd, HDC(wparam.0 as *mut _));
                LRESULT(1)
            }
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut paint);
                paint_screen(hwnd, dc);
                let _ = EndPaint(hwnd, &paint);
                LRESULT(0)
            }
            WM_WINDOWPOSCHANGED => {
                let pos = &*(lparam.0 as *const WINDOWPOS);
                if pos.hwndInsertAfter != HWND_TOPMOST {
                    let _ = SetWindowPos(
                        hwnd,
                        Some(HWND_TOPMOST),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                }
                LRESULT(0)
            }
            WM_DISPLAYCHANGE => {
                if let Some(shared) = super::guard::session_ptr() {
                    shared
                        .display_changed
                        .store(true, std::sync::atomic::Ordering::Release);
                }
                LRESULT(0)
            }
            WM_DESTROY => LRESULT(0),
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}

unsafe fn fill(hwnd: HWND, dc: HDC) {
    unsafe {
        let brush = CreateSolidBrush(marker_color());
        if brush.0.is_null() {
            return;
        }
        let mut rect = RECT::default();
        let _ = GetClientRect(hwnd, &mut rect);
        let _ = FillRect(dc, &rect, brush);
        let _ = DeleteObject(HGDIOBJ(brush.0));
    }
}

unsafe fn paint_screen(hwnd: HWND, dc: HDC) {
    unsafe {
        fill(hwnd, dc);
        let font = GetStockObject(windows::Win32::Graphics::Gdi::DEFAULT_GUI_FONT);
        let previous = SelectObject(dc, font);
        let _ = SetBkMode(dc, TRANSPARENT);
        let _ = SetTextColor(dc, COLORREF(0x00FF_FFFF));
        let mut rect = RECT::default();
        let _ = GetClientRect(hwnd, &mut rect);
        let height = rect.bottom - rect.top;
        rect.top += height / 3;
        let mut text = caption();
        let _ = DrawTextW(
            dc,
            &mut text,
            &mut rect,
            DT_CENTER | DT_WORDBREAK | DT_NOPREFIX,
        );
        text.fill(0);
        let _ = SelectObject(dc, previous);
    }
}

/// Drawn when neither Windows lock call could be confirmed. Ctrl+Alt+Del is
/// the secure attention sequence; the hook does not swallow it.
pub(crate) const OS_LOCK_NOTICE: &str =
    "Windows lock did not engage. Enter PIN. Ctrl+Alt+Del still reaches Windows.";

fn caption() -> Vec<u16> {
    let shared = super::guard::session_ptr();
    let prompt = shared
        .map(|shared| {
            shared
                .prompt_open
                .load(std::sync::atomic::Ordering::Acquire)
        })
        .unwrap_or(false);
    let chars = shared
        .map(|shared| shared.pin_chars.load(std::sync::atomic::Ordering::Acquire))
        .unwrap_or(0);
    let failed = shared
        .map(|shared| {
            shared
                .os_lock_error
                .load(std::sync::atomic::Ordering::Acquire)
        })
        .unwrap_or(false);
    let look = current_look();
    let time = unsafe { GetLocalTime() };
    let clock = if look.show_clock {
        format!("\n{:02}:{:02}", time.wHour, time.wMinute)
    } else {
        String::new()
    };
    let notice = if failed {
        format!("\n{OS_LOCK_NOTICE}")
    } else {
        String::new()
    };
    let custom = match look.message {
        Some(message) if !message.is_empty() => format!("\n{message}"),
        _ => String::new(),
    };
    let text = if prompt {
        let dots = "\u{25cf}".repeat(chars as usize);
        let (label, switch) = shared
            .map(|shared| {
                let pin = shared.offer_pin.load(std::sync::atomic::Ordering::Acquire);
                let password = shared
                    .offer_password
                    .load(std::sync::atomic::Ordering::Acquire);
                let hello = shared
                    .offer_hello
                    .load(std::sync::atomic::Ordering::Acquire);
                let method = shared
                    .prompt_method
                    .load(std::sync::atomic::Ordering::Acquire);
                let exhausted = shared
                    .password_exhausted
                    .load(std::sync::atomic::Ordering::Acquire);
                let offered_count = usize::from(pin) + usize::from(password) + usize::from(hello);
                let label = if method == super::session::METHOD_HELLO {
                    "Windows Hello\nPress Enter to verify".to_string()
                } else if exhausted && method == 1 {
                    "Windows password unavailable".to_string()
                } else if method == 1 {
                    "Enter Windows account password".to_string()
                } else {
                    format!("Enter {PRODUCT_DISPLAY_NAME} PIN")
                };
                let pin_unset_note = if !pin {
                    format!(
                        "\n{PRODUCT_DISPLAY_NAME} PIN is not set — use Windows Hello or your Windows password"
                    )
                } else {
                    String::new()
                };
                let switch = if exhausted && method == 1 && pin {
                    format!("\nEnter {PRODUCT_DISPLAY_NAME} PIN")
                } else if offered_count > 1 {
                    "\nTab switches unlock method".to_string()
                } else {
                    String::new()
                };
                let wrong = shared
                    .wrong_attempt
                    .load(std::sync::atomic::Ordering::Acquire);
                let wait_secs = super::session::backoff_remaining_secs(shared);
                let feedback = if wait_secs > 0 {
                    format!("\nToo many attempts — try again in {wait_secs}s")
                } else if wrong && method == 1 {
                    "\nIncorrect Windows password — try again".to_string()
                } else if wrong && method == 0 {
                    format!("\nIncorrect {PRODUCT_DISPLAY_NAME} PIN — try again")
                } else {
                    String::new()
                };
                (label, format!("{switch}{pin_unset_note}{feedback}"))
            })
            .unwrap_or_else(|| (format!("Enter {PRODUCT_DISPLAY_NAME} PIN"), String::new()));
        format!("{PRODUCT_DISPLAY_NAME}{clock}\n{label}{switch}\n{dots}{notice}{custom}")
    } else {
        let pin_unset_idle = shared
            .map(|s| !s.offer_pin.load(std::sync::atomic::Ordering::Acquire))
            .unwrap_or(false);
        let hint = if pin_unset_idle {
            format!(
                "\n{PRODUCT_DISPLAY_NAME} PIN is not set — unlock with Windows Hello or Windows password"
            )
        } else {
            String::new()
        };
        format!("{PRODUCT_DISPLAY_NAME}{clock}\nPress any key to unlock{hint}{notice}{custom}")
    };
    utf16(&text)
}

pub fn preview_window_title() -> String {
    format!("{PRODUCT_DISPLAY_NAME} — Preview")
}

/// Renders the configured lock-screen look inside a normal overlapped window
/// without installing any input hooks or locking the computer.
pub fn run_preview(look: LockScreenLook, timeout_ms: Option<u64>) -> i32 {
    let look = sanitize_look(look);
    *PREVIEW_LOOK
        .lock()
        .unwrap_or_else(|poison| poison.into_inner()) = look.clone();
    if register_preview_class().is_err() {
        return 1;
    }
    let width = 720;
    let height = 440;
    let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    let x = ((screen_w - width) / 2).max(40);
    let y = ((screen_h - height) / 2).max(40);
    let mut title = utf16(&preview_window_title());
    title.push(0);
    let Ok(hwnd) = (unsafe {
        CreateWindowExW(
            WS_EX_LAYERED,
            PREVIEW_CLASS_NAME,
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            x,
            y,
            width,
            height,
            None,
            None,
            Some(instance()),
            None,
        )
    }) else {
        return 1;
    };
    unsafe {
        apply_display_mode(hwnd, look.display);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = InvalidateRect(Some(hwnd), None, true);
        let _ = UpdateWindow(hwnd);
        if let Some(ms) = timeout_ms
            && ms > 0
        {
            let _ = SetTimer(
                Some(hwnd),
                PREVIEW_TIMER_ID,
                ms.min(u32::MAX as u64) as u32,
                None,
            );
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    0
}

fn register_preview_class() -> Result<(), ()> {
    static CLASS: OnceLock<Result<(), ()>> = OnceLock::new();
    *CLASS.get_or_init(|| {
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(preview_wnd_proc),
            hInstance: instance(),
            hbrBackground: HBRUSH(unsafe { GetStockObject(NULL_BRUSH) }.0),
            lpszClassName: PREVIEW_CLASS_NAME,
            ..WNDCLASSEXW::default()
        };
        let atom = unsafe { RegisterClassExW(&class) };
        if atom == 0 { Err(()) } else { Ok(()) }
    })
}

unsafe extern "system" fn preview_wnd_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match message {
            WM_ERASEBKGND => {
                fill(hwnd, HDC(wparam.0 as *mut _));
                LRESULT(1)
            }
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut paint);
                paint_preview(hwnd, dc);
                let _ = EndPaint(hwnd, &paint);
                LRESULT(0)
            }
            WM_KEYDOWN => {
                if wparam.0 as u16 == VK_ESCAPE.0 {
                    let _ = DestroyWindow(hwnd);
                    return LRESULT(0);
                }
                DefWindowProcW(hwnd, message, wparam, lparam)
            }
            WM_TIMER => {
                if wparam.0 == PREVIEW_TIMER_ID {
                    let _ = KillTimer(Some(hwnd), PREVIEW_TIMER_ID);
                    let _ = DestroyWindow(hwnd);
                    return LRESULT(0);
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}

unsafe fn paint_preview(hwnd: HWND, dc: HDC) {
    unsafe {
        fill(hwnd, dc);
        let font = GetStockObject(windows::Win32::Graphics::Gdi::DEFAULT_GUI_FONT);
        let previous = SelectObject(dc, font);
        let _ = SetBkMode(dc, TRANSPARENT);
        let _ = SetTextColor(dc, COLORREF(0x00FF_FFFF));
        let mut rect = RECT::default();
        let _ = GetClientRect(hwnd, &mut rect);
        let height = rect.bottom - rect.top;
        rect.top += height / 3;
        let look = PREVIEW_LOOK
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone();
        let time = GetLocalTime();
        let clock = if look.show_clock {
            format!("\n{:02}:{:02}", time.wHour, time.wMinute)
        } else {
            String::new()
        };
        let custom = match look.message {
            Some(message) if !message.is_empty() => format!("\n{message}"),
            _ => String::new(),
        };
        let mut text = utf16(&format!(
            "{PRODUCT_DISPLAY_NAME}{clock}\nPreview — press Esc or close window{custom}"
        ));
        let _ = DrawTextW(
            dc,
            &mut text,
            &mut rect,
            DT_CENTER | DT_WORDBREAK | DT_NOPREFIX,
        );
        text.fill(0);
        let _ = SelectObject(dc, previous);
    }
}

fn marker_color() -> COLORREF {
    COLORREF(
        u32::from(OVERLAY_MARKER.2) << 16
            | u32::from(OVERLAY_MARKER.1) << 8
            | u32::from(OVERLAY_MARKER.0),
    )
}

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn hwnd_from(value: isize) -> HWND {
    HWND(value as *mut std::ffi::c_void)
}
