# SoftLock User Guide

SoftLock is a Windows lock screen for computers that run AI agents and other software. It blocks physical keyboard and mouse input while your software keeps running on the real desktop.

## What SoftLock protects against

- **Walk-up physical input:** Blocks physical keyboard keys, mouse movement, mouse clicks, Precision Touchpad gestures, touch, pen, and game controllers while locked, while letting software-generated input continue to drive your desktop.
- **Screen peeking:** Covers every monitor with an opaque, dimmed, or see-through lock screen that is excluded from desktop capture so agents still see the real desktop underneath.
- **Accidental or casual tampering:** Hides Task Manager, Sign out, Switch user, Change password, Lock, and Shut down on the Ctrl+Alt+Del screen while locked, suppresses notification banners, and requires administrator credentials on UAC prompts.
- **Unexpected failures:** If SoftLock fails while locked, it switches to the real Windows lock, and your agents will pause until you sign in.

## What it doesn't protect against

SoftLock is designed for short unattended periods in everyday environments where you want software to keep running. It has clear, documented limits:

- **Not anti-theft and not a substitute for disk encryption:** Anyone with physical access can still unplug, reboot, or remove the drive from the computer. Turn on Windows BitLocker or Device Encryption to protect data at rest.
- **Remaining Ctrl+Alt+Del icons:** Windows handles Ctrl+Alt+Del before any application. While SoftLock hides Task Manager, Sign out, Switch user, Change password, Lock, and Shut down via policy, Windows may still display the **power**, **network**, and **accessibility** icons on the secure desktop. Restarting the computer ends at the real Windows sign-in screen. See [Ctrl+Alt+Del and UAC while locked](user-guide/ctrl-alt-del.md).
- **Surfaces that can appear above the overlay:** System secure-desktop prompts (Ctrl+Alt+Del, UAC credential prompts, Windows Hello) and certain privileged Windows system surfaces can render above the lock overlay. SoftLock relies on Windows authentication on those surfaces rather than trying to hide them.
- **Remote desktop and remote-control tools:** SoftLock blocks local physical input. In v1, remote-display sessions (such as RDP) are not passed through; if a remote tool is already authorized on your machine, SoftLock does not act as a firewall or remote-access blocker.
- **Power loss or forced reboot:** Holding the physical power button or cutting power forces a reboot to the Windows sign-in screen. On next startup, the background service automatically restores any Windows settings it changed.

## Everyday use

1. **Locking:** Press your configured hotkey (default `Ctrl+Alt+Shift+L`), click **Lock** in the SoftLock app, or choose **Lock now** from the system tray.
2. **Unlocking:** Press any key or click to open the unlock prompt, then authenticate with Windows Hello (fingerprint or PIN), your Windows account password, or your optional backup PIN.
3. **Lock for real:** Choose **Lock for real** from the tray menu to switch immediately to the real Windows lock screen (which pauses desktop-driving agents until you sign in).
4. **Settings and recovery:** Every setting chosen in the first-run setup wizard can be changed later in the Settings app. For background service details see [About the background service](SERVICE.md); for recovery steps see [Recovery Guide](RECOVERY.md).
