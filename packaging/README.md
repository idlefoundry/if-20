# Packaging and releases

The IF-20's installers, one per platform, as the CA-72 makes its own (its `scripts/package.sh`
and `scripts/installer/`). Each carries `LICENSE.txt` (GPL-3.0-or-later),
`THIRD-PARTY-NOTICES.txt` (written by `scripts/notices.py`; CI fails when it is out of date)
and `licenses/` (the vendored CLAP, clap-wrapper and AudioUnitSDK licences), beside the
plug-ins and inside each bundle's `Contents/Resources`.

| Platform | Installer | Made by | Installs |
|---|---|---|---|
| macOS 11+ (Apple silicon and Intel) | `IF-20-<version>-macOS.pkg` | `packaging/macos/package.sh` | `IF-20.vst3`, `IF-20.clap`, `IF-20.component` in `/Library/Audio/Plug-Ins/{VST3,CLAP,Components}` |
| Windows 10 or 11, 64-bit | `IF-20-<version>-Windows-setup.exe` | `packaging/windows/package.sh` (Inno Setup 6, `IF-20.iss`) | `IF-20.vst3` in `Common Files\VST3`, `IF-20.clap` in `Common Files\CLAP`, licences and uninstaller in `Program Files\Idle Foundry\IF-20` |
| Linux x86-64 | `IF-20-<version>-Linux-x86_64.tar.gz` | `packaging/linux/package.sh` | `install.sh`: `~/.clap`, `~/.vst3` (or `--system`: `/usr/lib/clap`, `/usr/lib/vst3`; `--prefix DIR`: `DIR/lib/{clap,vst3}`); `uninstall.sh` removes them |

The version is `[workspace.package] version` in `Cargo.toml`; a release tag is `v<version>`.

## Building one

```sh
# macOS: universal bundles (adds the two Rust targets with rustup when missing), then the .pkg
IF20_UNIVERSAL=1 scripts/bundle.sh && scripts/package.sh
# Windows (Git Bash, Inno Setup 6 installed) and Linux
scripts/bundle.sh && scripts/package.sh
```

The installer and its `.sha256` land in `target/packages/`. `scripts/package.sh` only dispatches
to `packaging/<os>/package.sh`.

Each platform has a `test-install.sh` that installs the installer, runs `scripts/validate.sh`
on the installed copies (`IF20_CLAP_BUNDLE`, `IF20_VST3_BUNDLE`, `IF20_COMPONENT_BUNDLE`) and
uninstalls them. The Linux one works in a throwaway home and prefix and is safe anywhere; the
macOS and Windows ones change the machine's plug-in folders and are meant for CI runners.

## Signing

Optional everywhere. Without credentials the installers still build, install and validate:
the macOS bundles are signed ad hoc and the `.pkg` is unsigned (Gatekeeper then asks for a
right-click, Open), and the Windows installer is unsigned (SmartScreen warns).

| Variable | Platform | Effect |
|---|---|---|
| `IF20_MACOS_SIGN_APP` | macOS | "Developer ID Application" identity: bundles signed with the hardened runtime and a timestamp |
| `IF20_MACOS_SIGN_INSTALLER` | macOS | "Developer ID Installer" identity: the `.pkg` signed |
| `IF20_NOTARY_PROFILE`, `IF20_NOTARY_KEYCHAIN` | macOS | `notarytool` keychain profile: the `.pkg` notarised, stapled and checked by Gatekeeper |
| `IF20_REQUIRE_NOTARIZATION=1` | macOS | a public release: fail rather than ship an installer that is not notarised |
| `IF20_WINDOWS_SIGN_PFX`, `IF20_WINDOWS_SIGN_PASSWORD` | Windows | Authenticode: the plug-in binaries, the installer and its uninstaller signed (`signtool`, SHA-256, RFC 3161 timestamp `IF20_WINDOWS_TIMESTAMP_URL`) |

In CI (`.github/workflows/release.yml`) the same come from the repository secrets
`MACOS_CERTIFICATES_P12`, `MACOS_CERTIFICATES_PASSWORD`, `MACOS_SIGN_APP_IDENTITY`,
`MACOS_SIGN_INSTALLER_IDENTITY`, `APPLE_ID`, `APPLE_TEAM_ID`, `APPLE_APP_PASSWORD`,
`WINDOWS_CERTIFICATE_PFX` and `WINDOWS_CERTIFICATE_PASSWORD`. None is set today.

## Releasing

1. Set `[workspace.package] version` in `Cargo.toml` (the plug-in inherits it:
   `version.workspace = true`, checked by `packaging/common.sh`), run
   `python3 scripts/notices.py`, merge.
2. Push the tag `v<version>`. `release.yml` builds the three installers, installs and validates
   each on a clean runner, waits for `ci.yml` on the same commit to pass on macOS, Windows and
   Linux (`packaging/ci-gate.sh`), then puts them with `SHA256SUMS.txt`, `LICENSE` and
   `THIRD-PARTY-NOTICES.txt` into a **draft** release (`packaging/release-draft.sh`; only that
   job can write to the repository). A release already published is never changed, and the
   draft's earlier `SHA256SUMS.txt` lines for files the run does not bring are kept
   (`packaging/test-release-draft.sh` tests both). A manual run (Actions, Release, Run
   workflow) on the tag with "dry run" unticked does the same.
3. As the CA-72's releases, a macOS installer that is not notarised is left out of the draft:
   build it on a Mac with the identities and a notary profile set
   (`IF20_UNIVERSAL=1 scripts/bundle.sh && IF20_REQUIRE_NOTARIZATION=1 scripts/package.sh`, with
   `IF20_MACOS_SIGN_APP`, `IF20_MACOS_SIGN_INSTALLER` and `IF20_NOTARY_PROFILE` set),
   upload it and its line of `SHA256SUMS.txt` to the draft, and publish.

Every pull request that touches `packaging/`, `scripts/`, `.github/workflows/`, `.cargo/` or
`crates/if20-plugin/scripts/` runs the same workflow as a dry run, so the installers are built
and checked on real macOS, Windows and Linux runners before they merge.
