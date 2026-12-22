> 2026-12-22 14:14 PST · Packaging only completed. Unsigned 0.2.0 candidate 91239ab on draft #137 descends from #136. Both 6/6 hosted workflows successful at final attempt. RC020-01 restore drill failure retained after retry. See docs/testing/RC020/README.md for hashes, signing and future qualification. Active development closed. Physical hold and installation, merge and publication restrictions unchanged.

> 2026-12-22 · ACTIVE DEVELOPMENT CLOSED · RELEASE HOLD · Draft #136 to main. Frozen source 30a1499, Neon RC-VERIFY PASS WITH CONCERNS for hosted CI only. No active implementation. Physical qualification blocked by owner. No install, merge, tag or publication. Read docs/RELEASE_HOLD.md from repository root first. Earlier status and assignments are historical.

# Signing and Publishing Releases

SoftLock uses Ed25519 ([minisign](https://jedisct1.github.io/minisign/)) signatures on both the update manifest and the MSI installer. The background service verifies both signatures itself with embedded public keys before running `msiexec`.

## Key separation

- **`stable` channel (`STABLE_PUBLIC_KEY`):** The private key **never** sits in GitHub Actions secrets. Stable releases are signed locally on the maintainer's machine.
- **`dev` channel (`DEV_PUBLIC_KEY`):** Uses a completely separate keypair. Its secret half is stored in GitHub Actions as `DEV_MINISIGN_SECRET_KEY` (with optional `DEV_MINISIGN_PASSWORD`) and used only by `.github/workflows/release-dev.yml`.

## One-time keypair setup

Generate two distinct minisign keypairs locally:

```powershell
minisign -G -p stable.pub -s stable.key
minisign -G -p dev.pub -s dev.key
```

1. Copy the second line (`RW...`) of `stable.pub` into `STABLE_PUBLIC_KEY` in `crates/softlock-core/src/updater.rs`.
2. Copy the second line (`RW...`) of `dev.pub` into `DEV_PUBLIC_KEY` in `crates/softlock-core/src/updater.rs`.
3. Store `stable.key` offline (encrypted backup; never commit it and never upload it to CI).
4. Upload the contents of `dev.key` to the repository secret `DEV_MINISIGN_SECRET_KEY` (and its passphrase to `DEV_MINISIGN_PASSWORD` if set).

## Publishing a `dev` release

Push a tag matching `v*-dev.*` (for example `v0.1.0-dev.1`) or dispatch `.github/workflows/release-dev.yml` manually. The workflow builds the release MSI, runs the release-binary test-hook scan, signs the MSI and `manifest-dev.json` with `DEV_MINISIGN_SECRET_KEY`, and uploads all four files to the `dev-latest` GitHub Release.

## Publishing a `stable` release (local signing)

1. Build the front end and release binaries on Windows:

```powershell
Push-Location crates\softlock-app
npm ci
npm run build
Pop-Location
cargo build --release --locked -p softlock-service -p softlock-lockhost -p softlock-broker -p softlock-app --features softlock-app/custom-protocol
$env:SOFTLOCK_RELEASE_SCAN_DIR = "$PWD\target\release"
cargo test --locked -p softlock-lockhost --test release_binary -- --nocapture product_release_binaries
```

2. Package the per-machine MSI:

```powershell
$version = "0.2.0" # Future versioned build only, never relabel the lab build
.\installer\windows\build-msi.ps1 -BinDir target\release -OutPath "target\release-stable\softlock-$version.msi" -Version "$version.0"
```

3. Sign the MSI locally with `stable.key`:

```powershell
$msi = "target\release-stable\softlock-$version.msi"
$sha = (Get-FileHash -Algorithm SHA256 -Path $msi).Hash.ToLowerInvariant()
minisign -S -s stable.key -m $msi -t "channel:stable version:$version file:softlock-$version.msi"
```

4. Write `target\release-stable\manifest-stable.json` and sign it with `stable.key`:

```powershell
$msiSig = Get-Content -Raw -Path "$msi.minisig"
$manifest = [ordered]@{
  schema_version   = 1
  channel          = "stable"
  version          = $version
  notes            = "Release notes for $version."
  published_at     = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
  artifact_url     = "https://github.com/whyarealltheuserstaken/softlock/releases/download/v$version/softlock-$version.msi"
  artifact_sha256  = $sha
  artifact_minisig = $msiSig
} | ConvertTo-Json -Depth 4
[System.IO.File]::WriteAllText("target\release-stable\manifest-stable.json", $manifest, (New-Object System.Text.UTF8Encoding $false))
minisign -S -s stable.key -m target\release-stable\manifest-stable.json -t "channel:stable version:$version"
```

5. Only after the verification, signing, rollback and authorization gates in [RELEASE_HOLD](RELEASE_HOLD.md), upload all four files (`softlock-$version.msi`, `softlock-$version.msi.minisig`, `manifest-stable.json`, `manifest-stable.json.minisig`) to the GitHub Release `v$version` marked as latest.
