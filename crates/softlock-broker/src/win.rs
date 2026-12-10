//! Windows Hello consent verifier via `IUserConsentVerifierInterop`.
//!
//! Creates a hidden foreground anchor window and explicitly calls
//! `AllowSetForegroundWindow(ASFW_ANY)` + `SetForegroundWindow` before
//! requesting verification so `CredentialUIBroker.exe` receives immediate
//! foreground focus (required for fingerprint sensors on Windows 11, per
//! Spike #9 findings).

use std::os::windows::io::FromRawHandle;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use softlock_core::{BrokerVerdictKind, HelloAvailability, PRODUCT_DISPLAY_NAME};
use windows::Security::Credentials::UI::{
    UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability,
};
use windows::Win32::Foundation::{
    CloseHandle, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, WAIT_OBJECT_0, WPARAM,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, WaitForSingleObject,
};
use windows::Win32::System::WinRT::{
    IUserConsentVerifierInterop, RO_INIT_SINGLETHREADED, RoGetActivationFactory, RoInitialize,
    RoUninitialize,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, BringWindowToTop, CreateWindowExW, DefWindowProcW,
    DestroyWindow, DispatchMessageW, EnumWindows, GetClassNameW, GetForegroundWindow,
    GetSystemMetrics, GetWindowThreadProcessId, HWND_TOPMOST, IsWindowVisible, MSG, PM_REMOVE,
    PeekMessageW, PostMessageW, RegisterClassW, SM_CXSCREEN, SM_CYSCREEN, SW_SHOW, SWP_NOMOVE,
    SWP_NOSIZE, SWP_SHOWWINDOW, SetForegroundWindow, SetWindowPos, ShowWindow, TranslateMessage,
    WINDOW_EX_STYLE, WM_CLOSE, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{HSTRING, PCWSTR, w};
use windows_future::{AsyncStatus, IAsyncOperation};

use crate::{ConsentOutcome, ConsentVerifier, run_broker_io};

const VERIFY_TIMEOUT: Duration = Duration::from_secs(60);

static CANCEL_EVENT: AtomicUsize = AtomicUsize::new(0);

fn is_cancelled() -> bool {
    let raw = CANCEL_EVENT.load(Ordering::Acquire);
    if raw == 0 {
        return false;
    }
    unsafe { WaitForSingleObject(HANDLE(raw as *mut std::ffi::c_void), 0) == WAIT_OBJECT_0 }
}

struct WindowsHelloVerifier;

impl ConsentVerifier for WindowsHelloVerifier {
    fn verify(&self, reason: &str) -> ConsentOutcome {
        verify_windows_hello(reason)
    }
}

pub fn run_service_broker() -> i32 {
    let mut read_handle = None;
    let mut write_handle = None;
    let mut cancel_handle = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--read" => read_handle = args.next().and_then(|v| v.parse::<usize>().ok()),
            "--write" => write_handle = args.next().and_then(|v| v.parse::<usize>().ok()),
            "--cancel" => cancel_handle = args.next().and_then(|v| v.parse::<usize>().ok()),
            _ => {}
        }
    }
    let (Some(read_handle), Some(write_handle)) = (read_handle, write_handle) else {
        eprintln!("usage: softlock-broker --service-broker --read HANDLE --write HANDLE");
        return 2;
    };
    if let Some(cancel) = cancel_handle {
        CANCEL_EVENT.store(cancel, Ordering::Release);
    }
    let mut read_file =
        unsafe { std::fs::File::from_raw_handle(read_handle as *mut std::ffi::c_void) };
    let mut write_file =
        unsafe { std::fs::File::from_raw_handle(write_handle as *mut std::ffi::c_void) };

    let code = match run_broker_io(&mut read_file, &mut write_file, &WindowsHelloVerifier) {
        Ok(_) => 0,
        Err(_) => 1,
    };
    let raw = CANCEL_EVENT.swap(0, Ordering::AcqRel);
    if raw != 0 {
        unsafe {
            let _ = CloseHandle(HANDLE(raw as *mut std::ffi::c_void));
        }
    }
    code
}

fn verify_windows_hello(reason: &str) -> ConsentOutcome {
    let initialized = unsafe { RoInitialize(RO_INIT_SINGLETHREADED) }.is_ok();
    let outcome = verify_inner(reason);
    if initialized {
        unsafe { RoUninitialize() };
    }
    outcome
}

fn verify_inner(reason: &str) -> ConsentOutcome {
    let Ok(avail_op) = UserConsentVerifier::CheckAvailabilityAsync() else {
        return ConsentOutcome {
            verdict: BrokerVerdictKind::Unavailable,
            availability: HelloAvailability::Unavailable,
        };
    };
    let Some(avail) = wait_async(&avail_op, Duration::from_secs(10)) else {
        return ConsentOutcome {
            verdict: BrokerVerdictKind::Unavailable,
            availability: HelloAvailability::Unavailable,
        };
    };
    match avail {
        UserConsentVerifierAvailability::Available => {}
        UserConsentVerifierAvailability::DeviceNotPresent
        | UserConsentVerifierAvailability::NotConfiguredForUser => {
            return ConsentOutcome {
                verdict: BrokerVerdictKind::NotEnrolled,
                availability: HelloAvailability::NotEnrolled,
            };
        }
        _ => {
            return ConsentOutcome {
                verdict: BrokerVerdictKind::Unavailable,
                availability: HelloAvailability::Unavailable,
            };
        }
    }

    let Ok(anchor) = create_anchor_window() else {
        return ConsentOutcome {
            verdict: BrokerVerdictKind::Unavailable,
            availability: HelloAvailability::Available,
        };
    };
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let fg = GetForegroundWindow();
        let fg_tid = if !fg.0.is_null() {
            GetWindowThreadProcessId(fg, None)
        } else {
            0
        };
        let my_tid = GetCurrentThreadId();
        let attached =
            fg_tid != 0 && fg_tid != my_tid && AttachThreadInput(my_tid, fg_tid, true).as_bool();
        let _ = SetWindowPos(
            anchor,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
        );
        let _ = ShowWindow(anchor, SW_SHOW);
        let _ = BringWindowToTop(anchor);
        let _ = SetForegroundWindow(anchor);
        if attached {
            let _ = AttachThreadInput(my_tid, fg_tid, false);
        }
    }

    let prompt = if reason.is_empty() {
        format!("Unlock {PRODUCT_DISPLAY_NAME}")
    } else {
        reason.to_string()
    };
    let result = request_for_window(anchor, &prompt);
    unsafe {
        let _ = DestroyWindow(anchor);
    }

    match result {
        Some(UserConsentVerificationResult::Verified) => ConsentOutcome {
            verdict: BrokerVerdictKind::Verified,
            availability: HelloAvailability::Available,
        },
        Some(UserConsentVerificationResult::Canceled) => ConsentOutcome {
            verdict: BrokerVerdictKind::Cancelled,
            availability: HelloAvailability::Available,
        },
        Some(UserConsentVerificationResult::DeviceNotPresent)
        | Some(UserConsentVerificationResult::NotConfiguredForUser) => ConsentOutcome {
            verdict: BrokerVerdictKind::NotEnrolled,
            availability: HelloAvailability::NotEnrolled,
        },
        _ => ConsentOutcome {
            verdict: BrokerVerdictKind::Rejected,
            availability: HelloAvailability::Available,
        },
    }
}

fn request_for_window(hwnd: HWND, message: &str) -> Option<UserConsentVerificationResult> {
    let class_id = HSTRING::from("Windows.Security.Credentials.UI.UserConsentVerifier");
    let interop: IUserConsentVerifierInterop = unsafe { RoGetActivationFactory(&class_id) }.ok()?;
    let text = HSTRING::from(message);
    let op: IAsyncOperation<UserConsentVerificationResult> =
        unsafe { interop.RequestVerificationForWindowAsync(hwnd, &text) }.ok()?;
    wait_async(&op, VERIFY_TIMEOUT)
}

fn dismiss_credential_dialog() {
    unsafe extern "system" fn enum_proc(hwnd: HWND, _lparam: LPARAM) -> windows::core::BOOL {
        unsafe {
            if IsWindowVisible(hwnd).as_bool() {
                let mut buf = [0u16; 128];
                let len = GetClassNameW(hwnd, &mut buf) as usize;
                if len > 0 {
                    let class_name = String::from_utf16_lossy(&buf[..len]);
                    if class_name == "Credential Dialog Xaml Host" {
                        let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                    }
                }
            }
        }
        true.into()
    }
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(0));
    }
}

fn cancel_and_drain<T: windows::core::RuntimeType>(op: &IAsyncOperation<T>) {
    let _ = op.Cancel();
    // In a WinRT STA, IAsyncOperation::Cancel() dispatches an out-of-process
    // COM/RPC cancellation to CredentialUIBroker.exe. Pump the STA message
    // loop until the operation leaves Started (up to 1s) so the Windows Hello
    // dialog actually closes before the broker exits.
    let deadline = Instant::now() + Duration::from_millis(1_000);
    while Instant::now() < deadline {
        pump_messages();
        match op.Status() {
            Ok(AsyncStatus::Started) => std::thread::sleep(Duration::from_millis(15)),
            _ => break,
        }
    }
    dismiss_credential_dialog();
    pump_messages();
}

fn wait_async<T: windows::core::RuntimeType>(
    op: &IAsyncOperation<T>,
    timeout: Duration,
) -> Option<T> {
    let started = Instant::now();
    while started.elapsed() < timeout {
        if is_cancelled() {
            cancel_and_drain(op);
            return None;
        }
        pump_messages();
        match op.Status().ok()? {
            AsyncStatus::Completed => return op.GetResults().ok(),
            AsyncStatus::Error | AsyncStatus::Canceled => return None,
            _ => std::thread::sleep(Duration::from_millis(15)),
        }
    }
    cancel_and_drain(op);
    None
}

fn pump_messages() {
    unsafe {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn create_anchor_window() -> windows::core::Result<HWND> {
    let class_name = w!("softlock_broker_anchor");
    unsafe {
        let module = GetModuleHandleW(PCWSTR::null())?;
        let instance = HINSTANCE(module.0);
        let class = WNDCLASSW {
            lpfnWndProc: Some(anchor_wnd_proc),
            hInstance: instance,
            lpszClassName: class_name,
            ..WNDCLASSW::default()
        };
        let _ = RegisterClassW(&class);
        let cx = GetSystemMetrics(SM_CXSCREEN);
        let cy = GetSystemMetrics(SM_CYSCREEN);
        let x = (cx / 2).max(0);
        let y = (cy / 2).max(0);
        CreateWindowExW(
            WINDOW_EX_STYLE(WS_EX_TOOLWINDOW.0 | WS_EX_TOPMOST.0),
            class_name,
            w!(""),
            WS_POPUP,
            x,
            y,
            1,
            1,
            None,
            None,
            Some(instance),
            None,
        )
    }
}

unsafe extern "system" fn anchor_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
