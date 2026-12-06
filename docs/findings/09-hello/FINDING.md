# Finding: Spike P6, Windows Hello above the overlay

Status: complete. Measured on Henry's Windows 11 laptop (Version 10.0.26300.9974, fingerprint + Windows Hello PIN, no face camera, passwordless Microsoft account).

Part of issue 09.

## Decision

- [x] Go. Windows Hello fingerprint and Windows Hello PIN through `CredentialUIBroker.exe` passthrough verified on real hardware (`hello result: Verified`). Proceed with tickets 21 and 22, incorporating the three hardware findings below.
- [ ] Fallback. Password plus the SoftLock PIN only, and Hello face or fingerprint only (no Hello PIN passthrough).

Checked by: Henry

Date: 2026-12-06

## Dependents

- Ticket 21: Unlock with the Windows account password, with backoff. (Laptop uses passwordless Windows Hello; password path remains supported for accounts that have a password.)
- Ticket 22: Unlock with Windows Hello through the Broker. Uses `CredentialUIBroker.exe` / `CredDialogHost.exe` signature-verified passthrough, foreground focus handoff, and in-dialog mouse passthrough.
- Ticket 19 / Lock Host guard: Must classify Windows touch/pen/Precision Touchpad synthesized clicks and scrolls (`MI_WP_SIGNATURE` `0xFF515700` even when `LLMHF_INJECTED` is set) as physical and monitor `WH_MOUSE_LL` liveness alongside `WH_KEYBOARD_LL`.

## Results

### Hello dialog above the overlay

Yes. `C:\Windows\System32\CredentialUIBroker.exe` rendered cleanly above the dark topmost overlay and returned `hello result: Verified` on both runs.

### Face

Not enrolled (laptop has no Windows Hello face camera).

### Fingerprint

Verified (`hello result: Verified`).

- Signature log: `signature file=C:\Windows\System32\CredentialUIBroker.exe verify=embedded status=0x00000000 trusted=true`
- Foreground log: `foreground pid=8400 path=C:\Windows\System32\CredentialUIBroker.exe trusted=true`
- Passthrough opened on `CredentialUIBroker.exe` and closed immediately on dialog close.
- **Foreground focus requirement:** When the prompt first launched, `WindowsTerminal.exe` kept foreground focus; Windows Hello fingerprint did not register until the Hello dialog had foreground focus. Ticket 22's Broker must explicitly grant foreground focus to the Hello prompt and keep focus pinned there while unlocking.

### PIN through passthrough

Verified (`hello result: Verified`).

- Signature log: `signature file=C:\Windows\System32\CredentialUIBroker.exe verify=embedded status=0x00000000 trusted=true`
- Foreground log: `foreground pid=19676 path=C:\Windows\System32\CredentialUIBroker.exe trusted=true`
- Passthrough opened (`passthrough open`), accepted the Windows Hello PIN, and closed immediately (`passthrough closed`).

### Win, Alt+Tab, and Ctrl+Shift+Esc during passthrough

Blocked (special keys, keyboard, and trackpad movement did not register in the blocker; `Ctrl+Alt+Del` still reached Windows as expected).

### Passthrough ended when the dialog closed

Yes (`passthrough closed` logged immediately when `CredentialUIBroker.exe` exited and focus left the trusted credential UI).

### Password offline, Microsoft account

Skipped: laptop uses passwordless Windows Hello (Windows did not offer a Microsoft account password option).

### Hardware security and UX findings for Lock Host & Ticket 22

1. **Foreground focus & in-dialog mouse during unlock (Ticket 22):**
   - The Broker must bring the Windows Hello dialog to the foreground so fingerprint works immediately without clicking, and keep focus from being stolen away.
   - While locked (no unlock dialog open), keyboard and mouse stay 100% blocked. While the trusted Windows Hello dialog is open, allow both physical keyboard and physical mouse **inside the Hello dialog's bounds** (so the owner can click "More choices" -> "PIN" / "Cancel" / "OK"), while blocking clicks outside the dialog and blocking system chords (`Win`, `Alt+Tab`, `Ctrl+Shift+Esc`).
2. **Precision Touchpad click/scroll bypass (`MI_WP_SIGNATURE`):**
   - Trackpad tap/click leaked past `WH_MOUSE_LL` when the hook only checked `LLMHF_INJECTED == 0`, because Windows Precision Touchpad synthesizes taps/scrolls with `LLMHF_INJECTED` and `MI_WP_SIGNATURE` (`0xFF515700`).
   - Hardened `softlock-lockhost` classifier to treat `MI_WP_SIGNATURE` (`(extra_info & 0xFFFF_FF00) == 0xFF51_5700`) as `InputClass::Physical` so Precision Touchpad taps and scrolls are always swallowed while locked.
3. **Mouse-hook liveness after `Ctrl+Alt+Del`:**
   - After `Ctrl+Alt+Del` -> Cancel in the medium-integrity spike (which had no mouse liveness probe), mouse movement and scrolling briefly leaked on other screens.
   - Hardened `softlock-lockhost` liveness monitor to probe **both** `WH_KEYBOARD_LL` and `WH_MOUSE_LL` (zero-delta no-op mouse marker) and fail closed immediately if either hook stops answering.
