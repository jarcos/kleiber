# Releasing Kleiber for macOS

Pushing a `vX.Y.Z` tag runs [`.github/workflows/release.yml`](../.github/workflows/release.yml): it runs `sh .gate`, builds an **Apple Silicon (arm64)** `Kleiber.app`, signs it with a Developer ID certificate under hardened runtime, generates signed Tauri updater artifacts (`Kleiber_aarch64.app.tar.gz`, `.sig`, and `latest.json`), notarizes and staples the app and the `.dmg`, checks both with Gatekeeper (`spctl --assess`), and **publishes** the GitHub Release. There is no draft step.

From `v0.1.1` onward, installed copies of `Kleiber.app` automatically check `latest.json` on startup and can download, verify, install, and relaunch into newer releases in one click.

Intel Macs are not supported by the published build.

## Required GitHub Secrets

| Secret | Content |
|---|---|
| `APPLE_CERTIFICATE` | Base64 of the exported **Developer ID Application** certificate and private key (`.p12`) |
| `APPLE_CERTIFICATE_PASSWORD` | Password chosen when exporting the `.p12` |
| `APPLE_API_KEY_P8` | Full text of the App Store Connect API key file (`.p8`) |
| `APPLE_API_KEY` | Key ID of that API key |
| `APPLE_API_ISSUER` | Issuer ID shown on the App Store Connect API page |
| `TAURI_SIGNING_PRIVATE_KEY` | Tauri updater minisign private key matching `plugins.updater.pubkey` in `src-tauri/tauri.conf.json` |

Never commit any of these files or values.

### Creating them

1. Join the Apple Developer Program and create a **Developer ID Application** certificate.
2. In Keychain Access → *My Certificates*, export it as a password-protected `.p12`, outside the repository:
   ```sh
   base64 -i certificate.p12 | gh secret set APPLE_CERTIFICATE
   gh secret set APPLE_CERTIFICATE_PASSWORD
   ```
3. In App Store Connect → *Users and Access* → *Integrations*, create a team API key with the **Developer** role. The `.p8` file can be downloaded only once.
   ```sh
   gh secret set APPLE_API_KEY_P8 < AuthKey_XXXXXXXXXX.p8
   gh secret set APPLE_API_KEY
   gh secret set APPLE_API_ISSUER
   ```
4. Delete the `.p12` and keep the `.p8` somewhere safe.

## Dry run

Builds, signs, and notarizes without publishing; the `.dmg` is attached to the workflow run as the `kleiber-dmg` artifact.

```sh
gh workflow run release.yml
gh run watch
```

## Cutting a release

1. Set the same version in `package.json`, `src-tauri/tauri.conf.json`, and `src-tauri/Cargo.toml` (run `sh .gate` so `Cargo.lock` follows), then commit to `main`.
2. Tag that commit and push the tag:
   ```sh
   git tag v0.1.0
   sh scripts/check-release-version.sh v0.1.0
   git push origin v0.1.0
   ```

## Verifying a download

```sh
shasum -a 256 -c SHA256SUMS
spctl --assess --type open --context context:primary-signature -vv Kleiber_*.dmg
xcrun stapler validate Kleiber_*.dmg
```

## When a release fails

- **Notarization rejected**: the job prints Apple's notary log with the offending file.
- **Signing fails**: check that the `.p12` includes the private key and has not expired.
- **Partial publish or re-run**: re-running the failed job is safe; `release.yml` clobbers release assets if the GitHub Release for the tag already exists.
- **Tag and version differ**: fix the manifests, then move the tag to the new commit. Only reuse a tag if no release was published for it.
