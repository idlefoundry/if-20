# The desktop application's resources

`scripts/standalone.sh` lays out the IF-20's desktop application (`if20-standalone`, built
with the `if20-plugin` feature `standalone-production`) from these files; the installers in
`packaging/` ship it.

- `com.idlefoundry.if20.png`, `IF-20.ico` and `IF-20.icns` are the application's icon on
  Linux, Windows and macOS. They are the IF-20's own large knob (a frame of
  `crates/if20-plugin/vst-pack/knob-large-atlas.png`), cropped and resized by `icons.sh`, and
  carry the IF-20's licence (GPL-3.0-or-later). Run `icons.sh` again after the knob's art
  changes; it needs ImageMagick 7 and Python 3, which the build does not.
- `IF-20.desktop` is the Linux menu entry. The installer writes the absolute path of the
  installed binary into its `Exec` line.
- `entitlements.plist` lets the hardened macOS application use the audio input the player
  chooses for the External Signal Processor. The application's `Info.plist` gives the reason
  macOS shows when it asks; playing with the input disabled never asks.

The application keeps its audio and MIDI settings and the instrument's state in its session
folder: `~/Library/Application Support/Idle Foundry/IF-20/Standalone` on macOS,
`%APPDATA%\Idle Foundry\IF-20\Standalone` on Windows and
`~/.local/share/idle-foundry/if-20/standalone` (or under `$XDG_DATA_HOME`) on Linux.
`--state-dir DIR` or `IF20_STANDALONE_STATE_DIR` chooses another; uninstalling keeps it.
