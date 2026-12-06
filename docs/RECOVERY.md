# SoftLock Recovery Guide

SoftLock is built to fail closed and restore every Windows setting automatically. Use the steps below if your computer ever crashes, loses power, or gets stuck after an unexpected shutdown.

## 1. After a fail-closed fallback or session disconnect

If SoftLock encountered an error while locked, it switched your computer to the real Windows lock or sign-in screen:

1. Sign back in using your normal Windows Hello fingerprint/PIN or Windows account password.
2. SoftLock automatically restores all hardened Windows policies once you sign in.

## 2. Repair settings from the Start menu

If you suspect a Windows setting (such as Task Manager or Ctrl+Alt+Del options) was left changed after a hard power loss:

1. Unlock or sign in to Windows as an administrator.
2. Open the Start menu and run **Repair SoftLock settings**.
3. The repair command reverts any leftover crash-safe journal entries and restores your exact pre-lock values. (Repair is refused while SoftLock is actively locked.)

## 3. Uninstalling SoftLock

- While unlocked, open **Windows Settings → Apps → Installed apps**, find **SoftLock**, and choose **Uninstall**.
- Uninstall is refused while SoftLock is locked. While unlocked, uninstalling reverts every journal, stops and removes the `SoftLock Agent` service, and deletes all installed files, startup entries, and recovery tasks.

## 4. Windows Safe Mode recovery

If Windows cannot start normally for any reason, boot into Windows Safe Mode (where third-party services do not auto-start), sign in as an administrator, and run **Repair SoftLock settings** or uninstall SoftLock from Settings.
