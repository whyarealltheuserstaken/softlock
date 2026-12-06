//! Physical versus injected input, plus the test-only simulated-physical class.
//!
//! On Windows an event is software input when the low-level hook sets
//! `LLKHF_INJECTED` or `LLMHF_INJECTED`. The test feature additionally treats
//! an injected event as simulated-physical when `dwExtraInfo` equals the
//! per-run nonce. Release builds compile this module without that branch.

#[cfg(feature = "live-fail-closed")]
use std::sync::atomic::AtomicBool;
#[cfg(feature = "simulated-physical")]
use std::sync::atomic::AtomicU64;
#[cfg(any(feature = "simulated-physical", feature = "live-fail-closed"))]
use std::sync::atomic::Ordering;

/// One low-level keyboard or mouse event, reduced to the fields classification needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HookInput {
    /// The hook reported `LLKHF_INJECTED` or `LLMHF_INJECTED`.
    pub injected: bool,
    /// `dwExtraInfo` from the hook structure.
    pub extra_info: u64,
}

/// How the lock host treats one input event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputClass {
    /// The hook did not mark the event injected.
    Physical,
    /// Software input. It passes through the guard.
    Injected,
    /// Test-only. Injected, and tagged with this run's nonce.
    #[cfg(feature = "simulated-physical")]
    SimulatedPhysical,
}

/// Microsoft's documented `dwExtraInfo` prefix for mouse events synthesized
/// from touch, pen, or Precision Touchpad gestures (`MI_WP_SIGNATURE`).
/// Windows marks those events with `LLMHF_INJECTED`, so checking only the
/// injected flag lets trackpad taps and two-finger scrolls bypass the guard
/// (observed on Henry's Windows 11 26300 laptop during Spike #9).
pub const MI_WP_SIGNATURE: u64 = 0xFF51_5700;
const MI_WP_SIGNATURE_MASK: u64 = 0xFFFF_FF00;

/// True when `dwExtraInfo` carries Windows' touch/pen/Precision Touchpad
/// synthesized-mouse signature (`MI_WP_SIGNATURE`).
pub fn is_touch_or_pen_synthesized(extra_info: u64) -> bool {
    (extra_info & MI_WP_SIGNATURE_MASK) == MI_WP_SIGNATURE
}

/// Classifies one hook event. Without the test feature, injected events stay injected,
/// except Windows touch/pen/Precision Touchpad synthesized events which are physical.
pub fn classify(input: HookInput) -> InputClass {
    #[cfg(feature = "simulated-physical")]
    {
        let _ = crate::marker::marker_bytes();
        let nonce = RUN_NONCE.load(Ordering::SeqCst);
        if input.injected && nonce != 0 && input.extra_info == nonce {
            return InputClass::SimulatedPhysical;
        }
    }
    // The journal test cannot strip `LLKHF_INJECTED` from another process.
    // Windows hands each hook the original flags. The tag counts only after
    // this process was armed and the runner gate passed. The magic value
    // alone is injected.
    #[cfg(feature = "live-fail-closed")]
    if PRESENT_INJECTED.load(Ordering::SeqCst)
        && runner_gate()
        && (input.extra_info == PRESENT_PHYSICAL_EXTRA
            || input.extra_info == (PRESENT_PHYSICAL_EXTRA & 0xFFFF_FFFF))
    {
        let _ = present_physical_marker();
        return InputClass::Physical;
    }
    if input.injected && is_touch_or_pen_synthesized(input.extra_info) {
        return InputClass::Physical;
    }
    if input.injected {
        InputClass::Injected
    } else {
        InputClass::Physical
    }
}

/// Browser, volume, media, and app-launch keys (`VK_BROWSER_BACK` 0xA6
/// through `VK_LAUNCH_APP2` 0xB7). SPEC user story 12 blocks media keys
/// from the physical keyboard while locked, but the HID consumer driver
/// delivers a laptop's volume knob and media keys as injected `VK_VOLUME_*`
/// with scan code 0, so the injected flag cannot tell them from an agent.
/// The guard swallows this range from every source while locked. Agents that
/// need volume use the audio API, not keys.
pub fn swallowed_even_if_injected(vk: u16) -> bool {
    (0xA6..=0xB7).contains(&vk)
}

/// `dwExtraInfo` the journal test writes. Same literal as `journal_live`.
#[cfg(feature = "live-fail-closed")]
const PRESENT_PHYSICAL_EXTRA: u64 = 0x5048_5953_5049_4E31;

#[cfg(feature = "live-fail-closed")]
static PRESENT_INJECTED: AtomicBool = AtomicBool::new(false);

/// The journal service passes `--present-physical` for the sign-in case.
/// The keys are injected, and this build counts them as physical. A release
/// build does not compile this. Arming does nothing unless the runner gate
/// passes, and [`classify`] checks that gate again.
#[cfg(all(feature = "live-fail-closed", windows))]
pub fn arm_present_physical() {
    if !runner_gate() {
        return;
    }
    PRESENT_INJECTED.store(true, Ordering::SeqCst);
    let _ = present_physical_marker();
}

/// The runner gate for every live-fail-closed test hook. The compile-time
/// feature is not enough: a binary that has the feature still refuses the
/// hook when this process is not allowed to lock.
#[cfg(feature = "live-fail-closed")]
pub(crate) fn runner_gate() -> bool {
    #[cfg(test)]
    if DENY_TEST_HOOKS.load(Ordering::SeqCst) {
        return false;
    }
    runner_allows_test_hooks()
}

#[cfg(feature = "live-fail-closed")]
fn runner_allows_test_hooks() -> bool {
    #[cfg(windows)]
    {
        softlock_windows::runner_may_lock().is_ok()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(all(test, feature = "live-fail-closed"))]
static DENY_TEST_HOOKS: AtomicBool = AtomicBool::new(false);

/// Unit tests force the runner gate shut. Production calls
/// [`runner_allows_test_hooks`].
#[cfg(all(test, feature = "live-fail-closed"))]
pub(crate) fn deny_test_hooks(deny: bool) {
    DENY_TEST_HOOKS.store(deny, Ordering::SeqCst);
}

#[cfg(feature = "live-fail-closed")]
#[inline(never)]
fn present_physical_marker() -> &'static [u8] {
    std::hint::black_box(b"softlock-present-physical-pin")
}

/// Per-run nonce written into `dwExtraInfo` by seam tests.
#[cfg(feature = "simulated-physical")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunNonce(u64);

#[cfg(feature = "simulated-physical")]
impl RunNonce {
    /// Draws a non-zero nonce. Zero means "no test nonce" inside [`classify`].
    pub fn random() -> Result<Self, getrandom::Error> {
        let mut bytes = [0u8; 8];
        getrandom::getrandom(&mut bytes)?;
        let value = u64::from_le_bytes(bytes) | 1;
        Ok(Self(value))
    }

    /// Test helper. Production callers use [`Self::random`] so the nonce comes from the CSPRNG.
    #[cfg(test)]
    pub const fn from_raw(raw: u64) -> Self {
        Self(raw)
    }

    /// Rebuilds a nonce the seam passed in. Zero is not a nonce.
    pub const fn from_extra(raw: u64) -> Option<Self> {
        if raw == 0 { None } else { Some(Self(raw)) }
    }

    pub const fn as_extra_info(self) -> u64 {
        self.0
    }
}

#[cfg(feature = "simulated-physical")]
static RUN_NONCE: AtomicU64 = AtomicU64::new(0);

/// The nonce installed for this process, or zero when none is installed.
///
/// Only the Windows lock guard reads this (mouse hooks surface 32-bit
/// `dwExtraInfo`). CI runs `simulated-physical` without `dev-launch`, so the
/// accessor stays cfg-gated instead of using `allow(dead_code)`.
#[cfg(all(windows, feature = "dev-launch", feature = "simulated-physical"))]
pub(crate) fn current_run_nonce() -> u64 {
    RUN_NONCE.load(Ordering::SeqCst)
}

/// Installs the nonce for this process. Pass [`RunNonce::random`] once per test run.
#[cfg(feature = "simulated-physical")]
pub fn set_run_nonce(nonce: RunNonce) {
    RUN_NONCE.store(nonce.as_extra_info(), Ordering::SeqCst);
}

/// Forgets the nonce. Later injected events are classified as injected.
#[cfg(feature = "simulated-physical")]
pub fn clear_run_nonce() {
    RUN_NONCE.store(0, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::{HookInput, InputClass, classify, swallowed_even_if_injected};

    /// Laptop volume knobs and media keys arrive through the HID consumer
    /// driver as injected `VK_VOLUME_*` with scan code 0 (Henry's ThinkBook,
    /// 24 Nov 2026). They must not pass as agent input.
    #[test]
    fn media_volume_browser_and_launch_keys_are_swallowed_even_if_injected() {
        for vk in 0xA6..=0xB7u16 {
            assert!(swallowed_even_if_injected(vk), "vk 0x{vk:02X} passes");
        }
        for vk in [0x41u16, 0x0D, 0x09, 0x7C, 0xA5, 0xB8, 0xBA] {
            assert!(!swallowed_even_if_injected(vk), "vk 0x{vk:02X} blocked");
        }
    }

    #[test]
    fn touch_pen_and_precision_touchpad_synthesized_events_are_physical() {
        for extra in [
            super::MI_WP_SIGNATURE,
            super::MI_WP_SIGNATURE | 0x80,
            super::MI_WP_SIGNATURE | 0x01,
            0xFFFF_FFFF_FF51_5780,
        ] {
            assert_eq!(
                classify(HookInput {
                    injected: true,
                    extra_info: extra,
                }),
                InputClass::Physical,
                "MI_WP_SIGNATURE 0x{extra:X} must be swallowed as physical"
            );
        }
        assert_eq!(
            classify(HookInput {
                injected: true,
                extra_info: 0,
            }),
            InputClass::Injected,
            "normal agent SendInput with extra_info=0 must stay injected"
        );
    }

    #[cfg(not(feature = "simulated-physical"))]
    #[test]
    fn release_classifier_keeps_a_nonce_looking_event_injected() {
        let tagged = classify(HookInput {
            injected: true,
            extra_info: 0xA5A5_5A5A_1234_5678,
        });
        assert_eq!(tagged, InputClass::Injected);
        let hardware = classify(HookInput {
            injected: false,
            extra_info: 0xA5A5_5A5A_1234_5678,
        });
        assert_eq!(hardware, InputClass::Physical);
    }

    #[cfg(feature = "live-fail-closed")]
    #[test]
    fn the_magic_extra_stays_injected_until_the_runner_gate_is_open() {
        use std::sync::atomic::Ordering;
        super::PRESENT_INJECTED.store(false, Ordering::SeqCst);
        let magic = HookInput {
            injected: true,
            extra_info: super::PRESENT_PHYSICAL_EXTRA,
        };
        let truncated = HookInput {
            injected: true,
            extra_info: super::PRESENT_PHYSICAL_EXTRA & 0xFFFF_FFFF,
        };
        assert_eq!(classify(magic), InputClass::Injected);
        assert_eq!(classify(truncated), InputClass::Injected);
        super::PRESENT_INJECTED.store(true, Ordering::SeqCst);
        super::deny_test_hooks(true);
        assert_eq!(
            classify(magic),
            InputClass::Injected,
            "an armed tag is still injected when the runner gate is shut"
        );
        super::deny_test_hooks(false);
        if super::runner_gate() {
            assert_eq!(classify(magic), InputClass::Physical);
        } else {
            assert_eq!(classify(magic), InputClass::Injected);
        }
        let other = classify(HookInput {
            injected: true,
            extra_info: 1,
        });
        assert_eq!(other, InputClass::Injected);
        super::PRESENT_INJECTED.store(false, Ordering::SeqCst);
    }

    #[cfg(feature = "simulated-physical")]
    #[test]
    fn nonce_tagged_injected_event_is_simulated_physical() {
        use super::{RunNonce, clear_run_nonce, set_run_nonce};

        let nonce = RunNonce::random().expect("nonce");
        assert_ne!(nonce.as_extra_info(), 0);
        set_run_nonce(nonce);

        let tagged = classify(HookInput {
            injected: true,
            extra_info: nonce.as_extra_info(),
        });
        assert_eq!(tagged, InputClass::SimulatedPhysical);

        let plain = classify(HookInput {
            injected: true,
            extra_info: 0,
        });
        assert_eq!(plain, InputClass::Injected);

        let other = classify(HookInput {
            injected: true,
            extra_info: nonce.as_extra_info() ^ 0x00FF_0000_0000_0000,
        });
        assert_eq!(other, InputClass::Injected);

        let hardware = classify(HookInput {
            injected: false,
            extra_info: nonce.as_extra_info(),
        });
        assert_eq!(hardware, InputClass::Physical);

        clear_run_nonce();
        let after_clear = classify(HookInput {
            injected: true,
            extra_info: nonce.as_extra_info(),
        });
        assert_eq!(after_clear, InputClass::Injected);

        let fixed = RunNonce::from_raw(0x1111_2222_3333_4444);
        set_run_nonce(fixed);
        assert_eq!(
            classify(HookInput {
                injected: true,
                extra_info: fixed.as_extra_info(),
            }),
            InputClass::SimulatedPhysical
        );
        clear_run_nonce();
        let _ = crate::marker::marker_bytes();
    }
}
