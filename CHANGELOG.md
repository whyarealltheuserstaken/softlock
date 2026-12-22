# SoftLock changelog

## 0.2.0 · proposed, unreleased

- Redesigned the Windows application shell, navigation, settings and status pages with adaptive layouts and keyboard focus handling.
- Separated unavailable or uncertain protection from confirmed service state. Improved reconnection and handling of delayed responses.
- Preserved unsaved changes across navigation and asynchronous saves. Corrected rejected PIN and settings feedback and automatic-update preference handling.
- Added durable settings and revision recovery with writer coordination and interruption coverage. Preserved existing authentication policy.

See [draft release notes and qualification limits](docs/RELEASE_HOLD.md). Prior published baseline [v0.1.11](https://github.com/whyarealltheuserstaken/softlock/releases/tag/v0.1.11).
