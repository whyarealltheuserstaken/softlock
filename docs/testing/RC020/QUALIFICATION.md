# Future qualification only · blocked by owner
Unsigned Windows x64 RC 91239ab2ecfce1f2758995e0e15c71489c18e907 · WebView2 required. No installation authorized on working systems. This MSI can replace production SoftLock.
MSI SHA-256 2BD7F33F45854456850E2E18873354505E5C8849865E44B516A685A66E7905B3
Verify extracted files with Verify.ps1. The following procedure is dormant until authorized. Lab staff perform all VM work. For a signed successor repeat all verification against its new approved digest. Do not substitute a different installer under this checksum.

## Lab operator · checkpointed disposable x64 Windows client only
No owner credentials. Require a clean snapshot called BeforeSoftLock, disposable local account, separate authorized recovery operator with out-of-band VM console, x64 WebView2 runtime, test monitors and a harmless local task. Have the hypervisor operator demonstrate restoration first. Copy the approved hash-pinned lab directory into the guest. Verify the MSI hash against the independent repository record. If the SHA differs, stop. Retain redacted guest logs and timestamped outcomes outside the restored snapshot.

From an elevated prompt **inside the disposable guest only**, in the lab directory, after review of the package and recovery access, run

    certutil -hashfile SoftLock-0.2.0-x64.msi SHA256
    msiexec.exe /i SoftLock-0.2.0-x64.msi /L*v "%TEMP%\SoftLock-install.log" /norestart
    sc.exe query SoftLockAgent

Expect successful install, service running, all four installed files matching SHA256SUMS, and confirmed idle after startup. Reboot inside guest if required. No real work. Verify changed settings survive application restart, service restart while idle and guest reboot. Exercise rejection and recovery using test-only credentials. Confirm interruption leads to unknown or verified authorized fallback. Stop on any loss of control or misleading coverage. Require authorized return with the desktop, keyboard, pointer, hotkeys, display, power, network and Windows policies restored. Do not collect credential screens.

At confirmed idle remove using

    msiexec.exe /x SoftLock-0.2.0-x64.msi /L*v "%TEMP%\SoftLock-remove.log" /norestart
    sc.exe query SoftLockAgent

Expect successful removal and absent service, startup registration and installed payload. Preserve unrelated files. For upgrade use a separate v0.1.11 test snapshot and verify MSI actually upgrades, old settings remain available and no stale files remain. Run interrupted upgrade and rollback in another disposable copy. Never use an owner's existing installation. On any abnormality stop interaction, use the hypervisor console to power off the guest and restore BeforeSoftLock. Never attempt ad hoc credential or policy edits. Keep failed systems isolated. A VM snapshot cannot qualify physical input.

## Hardware operator · only after VM gates and independent signoff
Use a disposable physical client with a restorable image, Hello hardware and intended monitor array. Verify test PIN and Hello success, failure and cancellation, physical keyboard and mouse restriction, all displays including mixed DPI, hotplug, sleep and wake, harmless authorized agent continuity, no authorization by the agent, emergency recovery and full restoration. Ten consecutive clean cycles plus negative cases. Stop on one false protection claim, unexpected input, missed display, failed authorized return or restoration. Use the pretested recovery operator and lab image. Record candidate hash, Windows build, monitor layout, test type, expected and actual results plus redacted evidence. No private use until separately approved. See docs/testing/R10/ALPHA.md in the repository.
