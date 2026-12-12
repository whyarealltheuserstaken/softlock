//! One topmost, click-through, capture-excluded window per monitor.
//! Drawn with GDI so a layered window stays opaque. Direct2D hwnd targets
//! do not compose with `WS_EX_LAYERED`; the look ticket can revisit that.

use std::sync::OnceLock;

use softlock_core::{DisplayMode, LockScreenLook, PRODUCT_DISPLAY_NAME};
use windows::Win32::Foundation::HINSTANCE;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateSolidBrush, DT_CENTER, DT_NOPREFIX, DT_WORDBREAK, DeleteObject,
    DrawTextW, EndPaint, EnumDisplayMonitors, FillRect, GetStockObject, HBRUSH, HDC, HFONT,
    HGDIOBJ, HMONITOR, InvalidateRect, NULL_BRUSH, PAINTSTRUCT, SelectObject, SetBkMode,
    SetTextColor, TRANSPARENT, UpdateWindow,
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

#[cfg(feature = "simulated-physical")]
use super::session::OVERLAY_MARKER;
use super::session::Shared;

const CLASS_NAME: PCWSTR = w!("softlock_overlay");
const HUD_CLASS_NAME: PCWSTR = w!("softlock_overlay_hud");
const PREVIEW_CLASS_NAME: PCWSTR = w!("softlock_preview");
const PREVIEW_TIMER_ID: usize = 1;

static LOCK_LOOK: std::sync::Mutex<LockScreenLook> = std::sync::Mutex::new(LockScreenLook {
    display: DisplayMode::Opaque,
    message: None,
    show_clock: true,
    clock_24h: true,
    show_date: true,
    show_unlock_hint: true,
    background_color: String::new(),
    text_color: String::new(),
    text_opacity: 100,
});

static PREVIEW_LOOK: std::sync::Mutex<LockScreenLook> = std::sync::Mutex::new(LockScreenLook {
    display: DisplayMode::Opaque,
    message: None,
    show_clock: true,
    clock_24h: true,
    show_date: true,
    show_unlock_hint: true,
    background_color: String::new(),
    text_color: String::new(),
    text_opacity: 100,
});

pub fn dimmed_alpha(percent: u8) -> u8 {
    ((u16::from(percent.clamp(10, 90)) * 255 + 50) / 100) as u8
}

fn text_alpha(percent: u8) -> u8 {
    ((u16::from(percent.clamp(30, 100)) * 255 + 50) / 100) as u8
}

fn parse_hex_color(value: &str) -> Option<(u8, u8, u8)> {
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some((r, g, b))
}

fn rgb_to_colorref(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(u32::from(b) << 16 | u32::from(g) << 8 | u32::from(r))
}

fn backdrop_color(look: &LockScreenLook) -> COLORREF {
    #[cfg(feature = "simulated-physical")]
    {
        let _ = look;
        marker_color()
    }
    #[cfg(not(feature = "simulated-physical"))]
    {
        let (r, g, b) = parse_hex_color(&look.background_color).unwrap_or((15, 23, 38));
        rgb_to_colorref(r, g, b)
    }
}

fn text_color_ref(look: &LockScreenLook) -> COLORREF {
    let (r, g, b) = parse_hex_color(&look.text_color).unwrap_or((255, 255, 255));
    rgb_to_colorref(r, g, b)
}

/// Chooses a colorkey close to `backdrop_color` (1 LSB away) that never matches
/// `text_color`, so antialiased GDI text blends smoothly without haloing while
/// keeping the HUD background completely transparent.
fn hud_colorkey(look: &LockScreenLook) -> COLORREF {
    let bg = backdrop_color(look).0;
    let fg = text_color_ref(look).0;
    let candidate = bg ^ 0x0001_0101;
    if candidate == fg {
        COLORREF(bg ^ 0x0002_0202)
    } else {
        COLORREF(candidate)
    }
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
    if parse_hex_color(&look.background_color).is_none() {
        look.background_color = softlock_core::DEFAULT_LOCK_BG_COLOR.to_string();
    }
    if parse_hex_color(&look.text_color).is_none() {
        look.text_color = softlock_core::DEFAULT_LOCK_TEXT_COLOR.to_string();
    }
    look.text_opacity = look.text_opacity.clamp(30, 100);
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
    let (created, hud_created) = build_windows()?;
    let (old, old_hud) = install(shared, created, hud_created);
    destroy_handles(&old_hud);
    destroy_handles(&old);
    Ok(())
}

fn build_windows() -> Result<(Vec<isize>, Vec<isize>), ()> {
    register_class()?;
    register_hud_class()?;
    let monitors = monitor_rects();
    if monitors.is_empty() {
        return Err(());
    }
    let mut created = Vec::with_capacity(monitors.len());
    let mut hud_created = Vec::with_capacity(monitors.len());
    for rect in monitors {
        let hwnd = match create_one(rect) {
            Ok(hwnd) => hwnd,
            Err(()) => {
                destroy_handles(&hud_created);
                destroy_handles(&created);
                return Err(());
            }
        };
        if !capture_exclusion_disabled_for_test()
            && unsafe { SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) }.is_err()
        {
            destroy_handles(&hud_created);
            destroy_handles(&created);
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            return Err(());
        }
        created.push(hwnd.0 as isize);
        if !capture_exclusion_disabled_for_test()
            && let Ok(hud) = create_one_hud(rect)
        {
            if unsafe { SetWindowDisplayAffinity(hud, WDA_EXCLUDEFROMCAPTURE) }.is_ok() {
                hud_created.push(hud.0 as isize);
            } else {
                unsafe {
                    let _ = DestroyWindow(hud);
                }
            }
        }
    }
    Ok((created, hud_created))
}

/// Publishes `created` as the overlay and returns the windows it replaced.
fn install(
    shared: &Shared,
    created: Vec<isize>,
    hud_created: Vec<isize>,
) -> (Vec<isize>, Vec<isize>) {
    let count = created.len() as u32;
    let old = std::mem::replace(
        &mut *shared
            .windows
            .lock()
            .unwrap_or_else(|poison| poison.into_inner()),
        created,
    );
    let old_hud = std::mem::replace(
        &mut *shared
            .hud_windows
            .lock()
            .unwrap_or_else(|poison| poison.into_inner()),
        hud_created,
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
    (old, old_hud)
}

pub(crate) fn destroy(shared: &Shared) {
    let hud_handles = std::mem::take(
        &mut *shared
            .hud_windows
            .lock()
            .unwrap_or_else(|poison| poison.into_inner()),
    );
    destroy_handles(&hud_handles);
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
    drop(windows);
    let hud_windows = shared
        .hud_windows
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    for hwnd in hud_windows.iter().copied() {
        unsafe {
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
        apply_display_mode(hwnd, &look);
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

fn create_one_hud(rect: RECT) -> Result<HWND, ()> {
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
            HUD_CLASS_NAME,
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
        let _ = SetLayeredWindowAttributes(
            hwnd,
            hud_colorkey(&look),
            text_alpha(look.text_opacity),
            LWA_COLORKEY | LWA_ALPHA,
        );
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

unsafe fn apply_display_mode(hwnd: HWND, look: &LockScreenLook) {
    unsafe {
        match look.display {
            DisplayMode::Opaque => {
                let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
            }
            DisplayMode::Dimmed { percent } => {
                let _ =
                    SetLayeredWindowAttributes(hwnd, COLORREF(0), dimmed_alpha(percent), LWA_ALPHA);
            }
            DisplayMode::Transparent => {
                let _ = SetLayeredWindowAttributes(hwnd, backdrop_color(look), 255, LWA_COLORKEY);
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

fn register_hud_class() -> Result<(), ()> {
    static CLASS: OnceLock<Result<(), ()>> = OnceLock::new();
    *CLASS.get_or_init(|| {
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(hud_wnd_proc),
            hInstance: instance(),
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default(),
            hbrBackground: HBRUSH(unsafe { GetStockObject(NULL_BRUSH) }.0),
            lpszClassName: HUD_CLASS_NAME,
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
                let look = current_look();
                fill_color(hwnd, HDC(wparam.0 as *mut _), backdrop_color(&look));
                LRESULT(1)
            }
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut paint);
                let look = current_look();
                fill_color(hwnd, dc, backdrop_color(&look));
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

unsafe extern "system" fn hud_wnd_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match message {
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_ERASEBKGND => {
                let look = current_look();
                fill_color(hwnd, HDC(wparam.0 as *mut _), hud_colorkey(&look));
                LRESULT(1)
            }
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut paint);
                paint_hud(hwnd, dc);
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
            WM_DESTROY => LRESULT(0),
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}

unsafe fn fill_color(hwnd: HWND, dc: HDC, color: COLORREF) {
    unsafe {
        let brush = CreateSolidBrush(color);
        if brush.0.is_null() {
            return;
        }
        let mut rect = RECT::default();
        let _ = GetClientRect(hwnd, &mut rect);
        let _ = FillRect(dc, &rect, brush);
        let _ = DeleteObject(HGDIOBJ(brush.0));
    }
}

unsafe fn create_ui_font(pixel_height: i32, weight: i32) -> HFONT {
    use windows::Win32::Graphics::Gdi::{
        FONT_CHARSET, FONT_CLIP_PRECISION, FONT_OUTPUT_PRECISION, FONT_QUALITY,
    };
    unsafe {
        CreateFontW(
            -pixel_height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            FONT_CHARSET(0),
            FONT_OUTPUT_PRECISION(0),
            FONT_CLIP_PRECISION(0),
            FONT_QUALITY(4), // ANTIALIASED_QUALITY
            0,
            w!("Segoe UI"),
        )
    }
}

fn format_clock_str(clock_24h: bool) -> String {
    let time = unsafe { GetLocalTime() };
    if clock_24h {
        format!("{:02}:{:02}", time.wHour, time.wMinute)
    } else {
        let (hour12, suffix) = match time.wHour {
            0 => (12, "AM"),
            1..=11 => (time.wHour, "AM"),
            12 => (12, "PM"),
            h => (h - 12, "PM"),
        };
        format!("{hour12}:{:02} {suffix}", time.wMinute)
    }
}

fn format_date_str() -> String {
    let time = unsafe { GetLocalTime() };
    let weekday = match time.wDayOfWeek {
        0 => "Sunday",
        1 => "Monday",
        2 => "Tuesday",
        3 => "Wednesday",
        4 => "Thursday",
        5 => "Friday",
        _ => "Saturday",
    };
    let month = match time.wMonth {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        _ => "December",
    };
    format!("{weekday}, {month} {}", time.wDay)
}

unsafe fn paint_hud(hwnd: HWND, dc: HDC) {
    unsafe {
        let look = current_look();
        fill_color(hwnd, dc, hud_colorkey(&look));
        let _ = SetBkMode(dc, TRANSPARENT);
        let _ = SetTextColor(dc, text_color_ref(&look));
        let mut rect = RECT::default();
        let _ = GetClientRect(hwnd, &mut rect);
        let height = rect.bottom - rect.top;
        let mut cursor_y = height / 4;

        if look.show_clock {
            let clock_font = create_ui_font(76, 300);
            let prev = SelectObject(dc, HGDIOBJ(clock_font.0));
            let mut clock_rect = RECT {
                left: rect.left,
                top: cursor_y,
                right: rect.right,
                bottom: cursor_y + 92,
            };
            let mut clock_text = utf16(&format_clock_str(look.clock_24h));
            let _ = DrawTextW(
                dc,
                &mut clock_text,
                &mut clock_rect,
                DT_CENTER | DT_NOPREFIX,
            );
            let _ = SelectObject(dc, prev);
            let _ = DeleteObject(HGDIOBJ(clock_font.0));
            cursor_y += 92;
        }

        if look.show_date {
            let date_font = create_ui_font(22, 400);
            let prev = SelectObject(dc, HGDIOBJ(date_font.0));
            let mut date_rect = RECT {
                left: rect.left,
                top: cursor_y,
                right: rect.right,
                bottom: cursor_y + 36,
            };
            let mut date_text = utf16(&format_date_str());
            let _ = DrawTextW(dc, &mut date_text, &mut date_rect, DT_CENTER | DT_NOPREFIX);
            let _ = SelectObject(dc, prev);
            let _ = DeleteObject(HGDIOBJ(date_font.0));
            cursor_y += 44;
        }

        let body_font = create_ui_font(22, 400);
        let prev = SelectObject(dc, HGDIOBJ(body_font.0));
        let mut body_rect = RECT {
            left: rect.left + 40,
            top: cursor_y + 12,
            right: rect.right - 40,
            bottom: rect.bottom - 40,
        };
        let mut text = caption_body(&look);
        let _ = DrawTextW(
            dc,
            &mut text,
            &mut body_rect,
            DT_CENTER | DT_WORDBREAK | DT_NOPREFIX,
        );
        text.fill(0);
        let _ = SelectObject(dc, prev);
        let _ = DeleteObject(HGDIOBJ(body_font.0));
    }
}

/// Drawn when neither Windows lock call could be confirmed. Ctrl+Alt+Del is
/// the secure attention sequence; the hook does not swallow it.
pub(crate) const OS_LOCK_NOTICE: &str =
    "Windows lock did not engage. Enter PIN. Ctrl+Alt+Del still reaches Windows.";

fn caption_body(look: &LockScreenLook) -> Vec<u16> {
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
    let notice = if failed {
        format!("\n{OS_LOCK_NOTICE}")
    } else {
        String::new()
    };
    let custom = match &look.message {
        Some(message) if !message.is_empty() => format!("\n\n{message}"),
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
        format!("{label}{switch}\n\n{dots}{notice}{custom}")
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
        let unlock_line = if look.show_unlock_hint {
            format!("{PRODUCT_DISPLAY_NAME}\nPress any key to unlock")
        } else {
            PRODUCT_DISPLAY_NAME.to_string()
        };
        format!("{unlock_line}{hint}{notice}{custom}")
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
        apply_display_mode(hwnd, &look);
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
                let look = PREVIEW_LOOK
                    .lock()
                    .unwrap_or_else(|poison| poison.into_inner())
                    .clone();
                fill_color(hwnd, HDC(wparam.0 as *mut _), backdrop_color(&look));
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
        let look = PREVIEW_LOOK
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone();
        fill_color(hwnd, dc, backdrop_color(&look));
        let _ = SetBkMode(dc, TRANSPARENT);
        let _ = SetTextColor(dc, text_color_ref(&look));
        let mut rect = RECT::default();
        let _ = GetClientRect(hwnd, &mut rect);
        let mut cursor_y = (rect.bottom - rect.top) / 5;

        if look.show_clock {
            let clock_font = create_ui_font(60, 300);
            let prev = SelectObject(dc, HGDIOBJ(clock_font.0));
            let mut clock_rect = RECT {
                left: rect.left,
                top: cursor_y,
                right: rect.right,
                bottom: cursor_y + 72,
            };
            let mut clock_text = utf16(&format_clock_str(look.clock_24h));
            let _ = DrawTextW(
                dc,
                &mut clock_text,
                &mut clock_rect,
                DT_CENTER | DT_NOPREFIX,
            );
            let _ = SelectObject(dc, prev);
            let _ = DeleteObject(HGDIOBJ(clock_font.0));
            cursor_y += 72;
        }

        if look.show_date {
            let date_font = create_ui_font(18, 400);
            let prev = SelectObject(dc, HGDIOBJ(date_font.0));
            let mut date_rect = RECT {
                left: rect.left,
                top: cursor_y,
                right: rect.right,
                bottom: cursor_y + 30,
            };
            let mut date_text = utf16(&format_date_str());
            let _ = DrawTextW(dc, &mut date_text, &mut date_rect, DT_CENTER | DT_NOPREFIX);
            let _ = SelectObject(dc, prev);
            let _ = DeleteObject(HGDIOBJ(date_font.0));
            cursor_y += 36;
        }

        let body_font = create_ui_font(18, 400);
        let prev = SelectObject(dc, HGDIOBJ(body_font.0));
        let custom = match look.message {
            Some(message) if !message.is_empty() => format!("\n\n{message}"),
            _ => String::new(),
        };
        let hint_line = if look.show_unlock_hint {
            "\nPreview — press Esc or close window"
        } else {
            "\nPress Esc to close preview"
        };
        let mut body_rect = RECT {
            left: rect.left + 24,
            top: cursor_y + 8,
            right: rect.right - 24,
            bottom: rect.bottom - 24,
        };
        let mut text = utf16(&format!("{PRODUCT_DISPLAY_NAME}{hint_line}{custom}"));
        let _ = DrawTextW(
            dc,
            &mut text,
            &mut body_rect,
            DT_CENTER | DT_WORDBREAK | DT_NOPREFIX,
        );
        text.fill(0);
        let _ = SelectObject(dc, prev);
        let _ = DeleteObject(HGDIOBJ(body_font.0));
    }
}

#[cfg(feature = "simulated-physical")]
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
