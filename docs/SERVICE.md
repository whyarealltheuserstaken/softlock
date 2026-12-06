# About the Background Service

This page uses the same transparency copy shown in the SoftLock installer and in the Settings app (**About service**).

SoftLock Agent is a small background service that runs as LocalSystem so SoftLock can lock the screen, block physical input, and keep your software running safely.

If SoftLock fails while locked, it switches to the real Windows lock, and your agents will pause until you sign in.

## What the background service does

SoftLock Agent owns the lock state, starts the lock screen in your desktop session, watches its health, and restores every Windows setting when you unlock or after a crash or power loss.

## Why it needs administrator rights

A normal app cannot block physical input headed to elevated windows or change Windows lockdown policies. Running the guard as LocalSystem closes those loopholes and lets the service recover your settings automatically at the next startup.

## What it changes while locked

Before changing any Windows setting, SoftLock Agent records the original value in a crash-safe journal and restores it exactly on unlock or recovery:

- Ctrl+Alt+Del options: hides Task Manager, Lock, Change password, Sign out, Switch user, and Shut down while locked.
- User Account Control: requires administrator credentials on the secure desktop and denies standard-user elevation prompts while locked.
- Input loopholes: blocks physical keyboard and mouse input, and can disable touch, pen, game controllers, and accessibility input tools while locked.
- Display and notifications: covers every monitor with a capture-excluded lock screen and suppresses toast banners while locked.
- Power and safety: keeps the computer awake within your battery and heat limits, ignores power-button taps while locked, and can pause apps you chose.

## What it never does

SoftLock Agent stays local and minimal:

- No network connections except optional update checks, which you can turn off.
- No telemetry, analytics, or crash uploads.
- No reading, indexing, or copying your personal files.
- No unlock command on its public interface: nothing outside the lock screen can unlock your computer.

## How to remove it

Uninstall SoftLock normally from Windows Settings → Apps. Uninstall is refused while the computer is locked. While unlocked, uninstall reverts every journal, stops and removes SoftLock Agent, and removes all installed files, startup entries, and recovery tasks. An administrator can also run "Repair SoftLock settings" from the Start menu after an unexpected shutdown.
