# Code Signing Policy

This document describes the Windows Authenticode code-signing policy for SoftLock releases.

## Purpose

Windows release binaries (`softlock-service.exe`, `softlock-lockhost.exe`, `softlock-broker.exe`, `softlock-app.exe`) and the per-machine MSI installer (`softlock-<version>.msi`) are Authenticode-signed so users can verify publisher integrity and Windows Defender SmartScreen can establish publisher reputation.

In addition to Authenticode, SoftLock's in-app updater independently verifies Ed25519 (`minisign`) signatures on both the channel manifest and the MSI installer before invoking Windows Installer.

## Supported Signing Providers

SoftLock's build script (`installer/windows/build-msi.ps1`) and `.github/workflows/release-signed.yml` support two cloud-HSM Authenticode signing paths (no private keys stored in Git):

1. **SignPath Foundation (Free Open-Source Program)**
   - Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).
   - Signing requests are submitted exclusively from protected GitHub Actions builds triggered by repository maintainers.
   - Every release signing request requires explicit maintainer approval in the SignPath dashboard before the HSM signs the artifact.
   - Required GitHub secrets / variables when enabled:
     - `SIGNPATH_API_TOKEN` (secret)
     - `SIGNPATH_ORG_ID` (variable)
     - `SIGNPATH_PROJECT_SLUG` (variable, e.g. `softlock`)
     - `SIGNPATH_SIGNING_POLICY_SLUG` (variable, e.g. `release-signing`)

2. **Azure Artifact Signing (formerly Azure Trusted Signing)**
   - Uses Microsoft Entra OIDC (`azure/login@v2`) + `azure/trusted-signing-action@v0.5.1` to sign all 4 `.exe` binaries and the `.msi` with SHA-256 + RFC 3161 timestamping (`http://timestamp.acs.microsoft.com`).
   - Required GitHub secrets / variables when enabled:
     - `AZURE_CLIENT_ID`, `AZURE_TENANT_ID`, `AZURE_SUBSCRIPTION_ID` (secrets)
     - `AZURE_SIGNING_ENDPOINT` (variable, e.g. `https://eus.codesigning.azure.net/`)
     - `AZURE_SIGNING_ACCOUNT` (variable)
     - `AZURE_SIGNING_CERT_PROFILE` (variable)

## Team Roles & Security Controls

- **Committers & Reviewers:** Repository maintainers with GitHub 2FA enforced.
- **Approvers:** Project owner (`whyarealltheuserstaken`) approves every release signing request.
- **Pre-signing checks:** Every release build runs `cargo test --locked -p softlock-lockhost --test release_binary -- product_release_binaries` to confirm zero test-only hooks (`simulated-physical`, `live-fail-closed`) are present in release binaries before packaging or signing.

## Privacy Policy

SoftLock is a local-first Windows desktop application. It does not collect analytics, telemetry, or personal data. Update checks (which can be disabled in Settings) only fetch static signed manifest files from GitHub Releases.
