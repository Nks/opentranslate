# Apple Code Signing & Notarization

This document describes the **actual** signing state of the native
macOS app, and the path to proper Developer ID signing when that becomes
a project decision.

> **Current state:** the app is **ad-hoc signed** (`codesign --force
> --deep --sign -`). There is no Developer ID identity, no hardened
> runtime, no entitlements file in this repository, and **no
> notarization**. This is a tracked gap: G-1 in
> `docs/threat-model.md`, deferred intent B-032 in
> `docs/rust-next/STATE.md` ("Deferred from the old backlog"). Nothing
> below is wired into a build today; sections 3 onward describe the
> future change only.

---

## 1. What the build does today

- `macos/project.yml` sets `CODE_SIGN_IDENTITY: "-"` with
  `CODE_SIGN_STYLE: Manual` and `ENABLE_HARDENED_RUNTIME: NO` for every
  configuration. The deployment target is macOS 15.0 and `ARCHS: arm64`.
  No `com.apple.security.*` entitlements are attached: an ad-hoc
  signature carries none, and the app is not sandboxed.
- `macos/Scripts/build-dmg.sh` signs the staged `OpenTranslate.app` ad
  hoc, prints the signature description with `codesign -dvv`, and fails
  the build unless `codesign --verify --deep --strict` accepts the
  bundle. The dmg container itself is not signed.
- `.github/workflows/package.yml` mounts the built dmg and re-runs
  `codesign --verify --deep --strict` on `OpenTranslate.app` inside it.

An ad-hoc signature seals `Info.plist` and the bundle resources: the
first-open warning Gatekeeper shows offers the normal bypass instead of
reporting the app as damaged. What it cannot do is pass Gatekeeper
silently: the signature has no team identity behind it, so it is not
notarizable and the first open still requires the user bypass described
in [install.md](install.md).

### Why an identity would also help the Keychain

The core stores provider keys as generic password items in the macOS
Keychain through the `keyring` crate. Keychain access control binds an
item to the code signature that created it: with an ad-hoc identity,
every rebuild is a "different app", so a key saved by one build can
prompt the user again in another (`rust/MAP.md`, secrets-fixes entry of
2026-12-01, and the facts note of 2026-12-03). A stable Developer ID
signature removes that churn.

---

## 2. Verify the current signature

`build-dmg.sh` does not leave its signed bundle on disk: it signs and
verifies a staged copy under a temporary `macos/build/dmg-stage.*`
directory that the script deletes on exit, and the derived-data app at
`macos/build/dd/Build/Products/Release/` is the pre-stage copy that
never received the notices or the script's `--force` re-sign. The
signed bundle that survives is the one inside the dmg, so verify
against the mounted dmg (the same check `package.yml` runs):

```bash
mount_dir="$PWD/.dmg-mount"
trap 'hdiutil detach "$mount_dir" >/dev/null 2>&1 || true' EXIT
hdiutil attach -nobrowse -readonly -mountpoint "$mount_dir" \
  "macos/build/dmg/opentranslate-desktop-<ver>-mac-arm64.dmg"
codesign --verify --deep --strict "$mount_dir/OpenTranslate.app"
codesign -dvv "$mount_dir/OpenTranslate.app"
```

`codesign -dvv` reports `Signature=adhoc`. `spctl --assess` **fails** on
this build and that is expected: without Developer ID plus
notarization, Gatekeeper assessment cannot pass, which is exactly the
bypass the install guide documents.

---

## 3. The future path to Developer ID (not configured)

Every step here is work that has not been done in this repository.

### 3.1 Prerequisites (outside the repo)

- An Apple Developer Program membership ($99/year).
- A **Developer ID Application** certificate (not "Mac App
  Distribution"; that is App Store only), with its private key exported
  as a `.p12`. A **Developer ID Installer** certificate is only needed
  for `.pkg` distribution; this project ships a dmg.
- The Team ID (10-character string from the Membership details page).
- An app-specific password (with two-factor auth on the Apple ID) for
  notarization.

Never commit the `.p12`, its password, the Apple ID or the
app-specific password: they live in CI secrets or environment variables.

### 3.2 Repository changes the build would need

- `macos/project.yml`: set `CODE_SIGN_IDENTITY` to the Developer ID
  identity and `ENABLE_HARDENED_RUNTIME` to `YES`, and add an
  entitlements file (none exists today). For this app the honest
  minimum is a sandbox-off, non-hardened-runtime-optional set: a
  `com.apple.security.network.client` entry if the sandbox is ever
  enabled; the app needs no JIT, no unsigned executable memory and no
  library-validation bypass, because the Rust core is statically linked
  into the binary and no interpreter loads code at runtime. Do not
  copy hardened-runtime boilerplate that enables more than the app
  uses.
- The signing/notarization steps belong in the script, in this order:
  build the app, sign with the Developer ID identity (the same
  `codesign` invocation site `build-dmg.sh` has today), create the dmg,
  notarize the dmg with `xcrun notarytool submit --wait`, staple the
  ticket (`xcrun stapler staple`), sign the dmg container itself, then
  re-run the `codesign --verify --deep --strict` check.
- CI would need the certificate and notarization credentials as
  secrets, and a decision on whether pull-request builds sign with them
  (same-repo pull requests can read repository secrets; the packaging
  pipeline retired with the old stack had flagged this as a question to
  re-answer once a real certificate exists).

### 3.3 Notarization commands (for when the identity exists)

```bash
xcrun notarytool submit "macos/build/dmg/opentranslate-desktop-<ver>-mac-arm64.dmg" \
  --apple-id "<apple-id>" --team-id "<team-id>" \
  --password "<app-specific-password>" --wait

xcrun notarytool log <submission-id> \
  --apple-id "<apple-id>" --team-id "<team-id>" \
  --password "<app-specific-password>"

xcrun stapler staple "macos/build/dmg/opentranslate-desktop-<ver>-mac-arm64.dmg"
```

`xcrun altool` is retired; `notarytool` is the only submission route.
Credentials can be kept once in the keychain with `xcrun notarytool
store-credentials` and referenced by profile name instead of typed.

### 3.4 CI wiring shape

The signing secrets would feed the `macos` job of
`.github/workflows/package.yml` only; local and pull-request builds can
keep the ad-hoc path (`build-dmg.sh` stays runnable without any
identity). A hardened-runtime build is only shippable together with a
notarization step: a hardened binary without a notarization ticket is
worse than today's plain ad-hoc build.

---

## 4. Decision record

- Ad-hoc signing is the shipped state; provenance attestation on the
  GitHub release (plus `SHA256SUMS.txt`) is the interim verification
  path (`docs/threat-model.md`, T-S-01 and gap G-1).
- Developer ID signing and notarization stay deferred until a signing
  identity exists for the project (B-032 in `docs/rust-next/STATE.md`).
  Until then, no document, script or workflow in this repository may
  claim signing, notarization or a stable code identity as present.
