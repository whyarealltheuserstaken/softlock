# SoftLock Terms and Safety Disclosure

SoftLock is free and open-source software licensed under the Apache License 2.0.

## Fail-closed guarantee

If SoftLock fails while locked, it switches to the real Windows lock, and your agents will pause until you sign in.

## Important limitations

- SoftLock is **not anti-theft** software. It cannot prevent someone with physical possession of your computer from powering it off, rebooting it, or removing its storage.
- SoftLock is **not a substitute for disk encryption**. Always enable BitLocker or Windows Device Encryption to protect your files if your computer is lost or stolen.
- SoftLock is provided "as is", without warranty of any kind, as set out in the Apache License 2.0 (`LICENSE`).
