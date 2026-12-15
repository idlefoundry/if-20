# Packaging and releases

The IF-20's installers, one per platform, as the CA-72 makes its own (its `scripts/package.sh`
and `scripts/installer/`). Each carries `LICENSE.txt` (Apache-2.0 + `TRADEMARKS.md`),
`THIRD-PARTY-NOTICES.txt` (written by `scripts/notices.py`; CI fails when it is out of date)
and `licenses/` (the CLAP, clap-wrapper, AudioUnitSDK and VST3 SDK licences), beside the
plug-ins and inside each bundle's `Contents/Resources`. Each also installs the desktop
application, which plays the IF-20 without an audio host (below).

| Platform | Installer | Made by | Installs |
|---|---|---|---|
| macOS 11+ (Apple silicon and Intel) | `IF-20-<version>-macOS.pkg` | `packaging/macos/package.sh` | `IF-20.vst3`, `IF-20.clap`, `IF-20.component` in `/Library/Audio/Plug-Ins/{VST3,CLAP,Components}`; `IF-20.app` in `/Applications` |
| Windows 10 or 11, 64-bit | `IF-20-<version>-Windows-setup.exe` | `packaging/windows/package.sh` (Inno Setup 6, `IF-20.iss`) | `IF-20.vst3` in `Common Files\VST3`, `IF-20.clap` in `Common Files\CLAP`; `IF-20.exe` (with a Start menu shortcut), licences and uninstaller in `Program Files\Idle Foundry\IF-20` |
| Linux x86-64 | `IF-20-<version>-Linux-x86_64.tar.gz` | `packaging/linux/package.sh` | `install.sh`: `~/.clap`, `~/.vst3`, `if20-standalone` in `~/.local/bin` with its menu entry and icon in `~/.local/share` (or `--system`: `/usr/lib/clap`, `/usr/lib/vst3`, `/usr/bin`, `/usr/share`; `--prefix DIR`: `DIR/lib/{clap,vst3}`, `DIR/bin`, `DIR/share`); `uninstall.sh` removes them |

Each format is a choice of its own in the macOS and Windows installers, the application too.

The version is `[workspace.package] version` in `Cargo.toml`; a release tag is `v<version>`.

## Building one

The bundle and standalone scripts use Python 3 and Git to stage the sources and licences
from the locked plugin-kit checkout. See [third_party](../third_party/README.md) for details.

```sh
# macOS: universal bundles (adds the two Rust targets with rustup when missing), the universal
# application, then the .pkg
IF20_UNIVERSAL=1 scripts/bundle.sh && scripts/standalone.sh && scripts/package.sh
# Windows (Git Bash, Inno Setup 6 installed) and Linux
scripts/bundle.sh && scripts/standalone.sh && scripts/package.sh
```

The installer and its `.sha256` land in `target/packages/`. `scripts/package.sh` only dispatches
to `packaging/<os>/package.sh`, which stops when the bundles or the application are missing.

Each platform has a `test-install.sh` that installs the installer, checks the application is
installed (and its menu entry or shortcut) and that its `--help` exits 0, runs
`scripts/validate.sh` on the installed plug-ins (`IF20_CLAP_BUNDLE`, `IF20_VST3_BUNDLE`,
`IF20_COMPONENT_BUNDLE`) and uninstalls them all, checking nothing is left. The Linux one works in a throwaway home and prefix and is safe anywhere; the
macOS and Windows ones change the machine's plug-in folders and are meant for CI runners.

## The desktop application

`scripts/standalone.sh` builds `if20-standalone` (the `if20-plugin` feature
`standalone-production`: the plug-in's editor in a window of its own, on plugin-kit's
standalone host, with audio and MIDI through cpal and midir) and lays it out in
`target/bundled`: `IF-20.app` on macOS (universal, for macOS 11.0, signed ad hoc with
`scripts/standalone/entitlements.plist`), `if20-standalone` with `IF-20.desktop` and its icon on
Linux, `IF-20.exe` with `IF-20.ico` on Windows, each with the MCP bridge `if20-mcp`
(`if20-mcp.exe` on Windows; in `Contents/MacOS` on macOS, signed before the application around
it) for AI agents (`crates/if20-plugin/src/agent.rs`). `IF20_STANDALONE_PROFILE` chooses the Cargo
profile (default `release`). The icons and the menu entry are in `scripts/standalone/`, whose
README says where they come from.

The application's audio and MIDI settings and the instrument's state are kept in its session
folder (`.../Idle Foundry/IF-20/Standalone` on macOS and Windows,
`~/.local/share/idle-foundry/if-20/standalone` on Linux; `--state-dir DIR` or
`IF20_STANDALONE_STATE_DIR` for another), which uninstalling keeps. `--no-devices` opens it
without audio or MIDI hardware; `--help` lists the options without opening a window, which is
what CI runs, since its runners have no audio devices.

## Signing

Optional everywhere. Without credentials the installers still build, install and validate:
the macOS bundles are signed ad hoc and the `.pkg` is unsigned (Gatekeeper then asks for a
right-click, Open), and the Windows installer is unsigned (SmartScreen warns).

| Variable | Platform | Effect |
|---|---|---|
| `IF20_MACOS_SIGN_APP` | macOS | "Developer ID Application" identity: bundles and `IF-20.app` signed with the hardened runtime and a timestamp (the application with its audio input entitlement) |
| `IF20_MACOS_SIGN_INSTALLER` | macOS | "Developer ID Installer" identity: the `.pkg` signed |
| `IF20_NOTARY_PROFILE`, `IF20_NOTARY_KEYCHAIN` | macOS | `notarytool` keychain profile: the `.pkg` notarised, stapled and checked by Gatekeeper |
| `IF20_REQUIRE_NOTARIZATION=1` | macOS | a public release: fail rather than ship an installer that is not notarised |
| `IF20_WINDOWS_SIGN_PFX`, `IF20_WINDOWS_SIGN_PASSWORD` | Windows | Authenticode: the plug-in binaries, `IF-20.exe`, the installer and its uninstaller signed (`signtool`, SHA-256, RFC 3161 timestamp `IF20_WINDOWS_TIMESTAMP_URL`) |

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
   Linux (`packaging/ci-gate.sh`), then puts them with `SHA256SUMS.txt`, `LICENSE`, `TRADEMARKS.md` and
   `THIRD-PARTY-NOTICES.txt` into a **draft** release (`packaging/release-draft.sh`; only that
   job can write to the repository). A release already published is never changed, and the
   draft's earlier `SHA256SUMS.txt` lines for files the run does not bring are kept
   (`packaging/test-release-draft.sh` tests both). A manual run (Actions, Release, Run
   workflow) on the tag with "dry run" unticked does the same.
3. As the CA-72's releases, a macOS installer that is not notarised is left out of the draft:
   build it on a Mac with the identities and a notary profile set
   (`IF20_UNIVERSAL=1 scripts/bundle.sh && scripts/standalone.sh && IF20_REQUIRE_NOTARIZATION=1 scripts/package.sh`, with
   `IF20_MACOS_SIGN_APP`, `IF20_MACOS_SIGN_INSTALLER` and `IF20_NOTARY_PROFILE` set),
   upload it and its line of `SHA256SUMS.txt` to the draft, and publish.

Every pull request that touches `packaging/`, `scripts/`, `.github/workflows/`, `.cargo/` or
`crates/if20-plugin/scripts/` runs the same workflow as a dry run, so the installers are built
and checked on real macOS, Windows and Linux runners before they merge.
