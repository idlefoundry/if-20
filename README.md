# IF-20

A semi-modular synthesizer for macOS, Windows and Linux, as a standalone application, VST3 and
CLAP plug-in, and an Audio Unit for macOS, by Idle Foundry. Its voice is modelled from the
circuit of a 1970s Japanese semi-modular synthesizer, the Korg MS-20 (early production, with
the Korg35 filters, REV 1, and the later REV 2 filters as a switch). Every board was
transcribed from the service manual into typed Rust and SPICE netlists and simulated in
ngspice 47. The real-time voice was then derived from those simulations and checked against
them.

It plays as the original did (one voice) or as up to ten whole instruments, one per note, in
stereo, with the patchbay, four extra LFOs, an arpeggiator, MPE and MIDI Learn on top.

It is open-source software licensed under Apache-2.0 (`LICENSE`).
Copyright © 2026 Idle Foundry Ltd. See `TRADEMARKS.md` for brand,
trademark, and proprietary paid 4K `.ifskin` skin pack terms.

**Status:** 0.1.x, in development. There is no published release yet: build it from source
(below), or take the installers a pull request's Release dry run makes.

## Contents

- [Installing](#installing)
- [Quick start](#quick-start)
- [The instrument](#the-instrument)
- [The patchbay](#the-patchbay)
- [The lower drawers: OUTPUT, LFO and ARP](#the-lower-drawers-output-lfo-and-arp)
- [Presets](#presets)
- [Settings and skin packs](#settings-and-skin-packs)
- [MIDI, MPE and MIDI Learn](#midi-mpe-and-midi-learn)
- [Standalone application](#standalone-application)
- [AI agents (MCP)](#ai-agents-mcp)
- [Where your files are](#where-your-files-are)
- [Building](#building)
- [Testing](#testing)
- [The repository](#the-repository)
- [Licence and trademarks](#licence-and-trademarks)

## Installing

1. Download the installer for your computer from the
   [releases page](https://github.com/idlefoundry/if-20/releases):

   | Computer | Download |
   |---|---|
   | macOS 11 or later, Apple silicon or Intel | `IF-20-<version>-macOS.pkg` |
   | Windows 10 or 11, 64-bit | `IF-20-<version>-Windows-setup.exe` |
   | Linux, x86-64 | `IF-20-<version>-Linux-x86_64.tar.gz` |

2. Run it. On Linux, unpack it and run the script in its folder:

   ```sh
   tar xzf IF-20-<version>-Linux-x86_64.tar.gz
   cd IF-20-<version>-Linux-x86_64
   ./install.sh            # or ./install.sh --system for every user
   ```

3. In your host, rescan the plug-ins or restart it. The IF-20 appears as an instrument by
   Idle Foundry, in VST3 and CLAP, and on macOS as an Audio Unit too.

Each format, and the standalone application, is a choice of its own in the macOS and Windows
installers. The plug-ins go into the usual folders:

| | VST3 | CLAP | Audio Unit | Application |
|---|---|---|---|---|
| macOS | `/Library/Audio/Plug-Ins/VST3` | `/Library/Audio/Plug-Ins/CLAP` | `/Library/Audio/Plug-Ins/Components` | `/Applications/IF-20.app` |
| Windows | `C:\Program Files\Common Files\VST3` | `C:\Program Files\Common Files\CLAP` | | `C:\Program Files\Idle Foundry\IF-20\IF-20.exe` |
| Linux | `~/.vst3` (`/usr/lib/vst3` with `--system`) | `~/.clap` (`/usr/lib/clap`) | | `~/.local/bin/if20-standalone` (`/usr/bin`) |

On Linux, `./install.sh --prefix DIR` puts everything under `DIR` instead, and
`./install.sh --uninstall` (with the same flags) removes it.

Installers built without signing credentials are unsigned. On macOS, Gatekeeper then asks you
to right-click the package and choose **Open**; on Windows, SmartScreen says "Windows protected
your PC": click **More info**, then **Run anyway**.

To uninstall: on macOS, delete `IF-20.vst3`, `IF-20.clap` and `IF-20.component` from the
folders above and `IF-20.app`; on Windows, find **IF-20** in **Settings › Apps** and choose
**Uninstall**; on Linux, run `./install.sh --uninstall`. Your presets, settings and standalone
session are kept.

## Quick start

1. Load the IF-20 on an instrument track (or open the standalone application) and play a few
   notes. The first preset, **Init Poly REV1**, is a plain sawtooth through both filters.
2. Turn the low-pass **CUTOFF** and **PEAK** dials: that is the Korg35 filter screaming, as the
   original does with its peak up.
3. Click the preset display in the rail under the panel to open the **preset menu**. Click a
   category (**< ALL PRESETS >** steps through them) or type a word, such as `acid`, `pad` or
   `drum`, to find a sound; click it to load it. The arrows either side of the display step
   through what the menu shows.
4. Drag a cable from an output jack on the patchbay (right of the panel) to an input: for
   example **EG 1 OUT** to **TOTAL** to sweep the pitch with the first envelope. Click a jack
   holding a cable to take it out; **CLEAR CABLES** in the rail takes them all out.
5. Click **SAVE** in the rail, type a name and press Enter: your sound is in the menu's **USER
   PRESETS** column, on this computer, for every project.

## The instrument

The upper panel is the MS-20's, control for control:

- **VCO 1 and VCO 2**: **WAVEFORM** (VCO 1: triangle, sawtooth, pulse with **PW**, white noise;
  VCO 2: sawtooth, square, narrow pulse, ring modulator) and **SCALE** (32' to 4'), VCO 2's
  **PITCH**, the master **TUNE** and **PORTAMENTO**.
- **MIXER**: VCO 1 and VCO 2 levels.
- **FREQUENCY MODULATION**: the depth from the modulation generator (**MG/T.EXT**) and from
  envelope 1 (**EG 1/EXT**).
- **HIGH PASS FILTER** and **LOW PASS FILTER**: **CUTOFF FREQUENCY**, **PEAK**, and the depths
  from the MG and envelope 2. **SYNC** and **FM** switches for the oscillators, and the filter
  type switch: **REV 1** (the Korg35 filters) or **REV 2** (the later OTA filters), shown in the
  preset display too, with the two revisions' levels matched.
- **MODULATION GENERATOR**: **WAVEFORM** (from falling sawtooth through triangle to rising ramp,
  and the pulse's width) and **FREQUENCY**.
- **EG 1** (delay, attack, release) and **EG 2** (hold, attack, decay, sustain, release).
- **ESP** (the external signal processor): input level, low and high cut, for the plug-in's
  **ESP Signal In** side-chain input in a host, or the audio input in the standalone application.
- **VOLUME**, the **TRIG** button, and the five lights.

Every control is a host parameter, for automation and MIDI Learn. Double-click a dial to return
it to its default; hold Shift while dragging to move it finely. **Ctrl-click** a dial
(**Cmd-click** on macOS) to type its value as the panel shows it (`5.5`, `40 %`, `HI`): Enter
sets it, held within the dial's range; Escape or a click elsewhere leaves it as it was, and text
that is not a value is refused with the reason in the preset display.

**QUALITY** in the rail chooses **LO** (the light voices: what a new instance starts with) or
**HI** (the costlier circuit numerics, closer to the ngspice reference); click **HI** again for
**ULTRA**, which also holds the REV 1 filters at four times oversampling (the **Ultra**
parameter). An offline render (a bounce or export) always plays ULTRA, whatever the switch says,
and live playback goes back to the switch's choice afterwards; the change is the voices' own
crossfade, never a click. Projects keep their own.

**PITCH** and **MOD**, the two small wheels at the right end of the preset display, bend the
pitch and move the modulation wheel with the mouse: the PITCH wheel springs back to its centre
when you let go, the MOD wheel stays where you leave it. A MIDI bend or mod wheel after them
takes over until you move them again.

**MACROS**: six automatable **Macro** parameters (0 to 100 %), each moving the dials you assign
to it by its own depth. Open SETTINGS > **MACROS**, click a macro to arm it, then click dials on
the panel to assign them (click one again to remove it); with a macro armed, the scroll wheel
over an assigned dial sets its depth (Shift for fine steps). Right-click a macro to clear it.
Macros are kept with the project and with presets, and can be MIDI-learned like any dial.

**Bypass**: the host's bypass switch fades the IF-20 out and back in over ten milliseconds,
without a click. The IF-20 reports no latency.

## The patchbay

The patchbay is the MS-20's, jack for jack. Drag from an output to an input to patch it, as many cables
as you like; the cables are kept with the project and with presets. The jacks are:

| Outputs | Inputs |
|---|---|
| MG triangle and square, EG 1 (normal and reverse), EG 2 (normal and reverse), keyboard CV and trigger, sample and hold, VCA, pink and white noise, the trigger switch, the ESP's amplifier, band-pass, CV, envelope and trigger, the wheel and the modulation wheel, signal and headphones | TOTAL (pitch), FREQ (VCO 2), EXT IN, HP and LP cutoff CV, initial gain, PWM, the V-trigger, Hz/V, S&H clock and input, VCA CV and input, EG 1 trigger, S-trigger, V/oct, and the ESP's input |

The factory presets in the **Modular** category (for example **S&H Filter Burble**, **Reverse EG
Swell** and **Keyboard Tracked Peak**) are patches to start from.

## The lower drawers: OUTPUT, LFO and ARP

The rail's **PANEL**, **OUTPUT**, **LFO** and **ARP** tabs open the drawer under the panel
(PANEL closes it).

- **OUTPUT**: **POLY** (up to ten voices, **VOICES** 2 to 10) or mono, **UNISON**, **ENTROPY**
  (each voice's small differences), **RETRIGGER**, the stereo stage (**WIDTH**, **INNER**,
  **DOUBLE**), **DRIVE**, **LEVEL** and **AUTO GAIN**, and a stereo scope.
- **LFO**: four extra LFOs (shape, rate or tempo sync, phase, fade, mono or per voice, unipolar,
  reverse). Drag an LFO's **OUT** onto any dial to modulate it; drag on the ring that appears to
  set the depth; Alt-right-click a dial to remove its routes. An LFO can also be patched to a
  patchbay input.
- **ARP**: an arpeggiator with a drawn contour: steps, octaves, gate, swing, hold, pitch and
  velocity invert and reverse, and per-step pitch, rests and ties. It plays at the host's tempo,
  from the first key you hold, and follows the sustain pedal. In the seven animated cabinets
  the drawer is built from the cabinet's own hardware: its knobs turn **OCTAVES**, **RATE**,
  **STEPS**, **GATE** and **SWING** over seven-segment readouts, and the glass shows the pitch
  contour above a live lane of the other layer (click the lane to edit that layer).
  **RETRIG** turns ties and muted repeats back into notes; **ALL NOTES** clears every rest and
  tie. While the arpeggiator plays behind another drawer, its tab keeps a soft glow.

## Presets

The IF-20 has **44 factory presets** in thirteen categories: Init, Bass, Acid, Lead, Brass,
Strings, Pad, Keys, Pluck, Drums, Arp, FX and Modular. Each is tagged (for example `rev2`,
`korg35`, `cable`, `percussive`) and has a one-line description.

**The preset menu** opens from the preset display in the rail:

- **< CATEGORY >**: click for the next category, right-click for the previous one, or use the
  Left and Right arrow keys. **ALL PRESETS** shows every one.
- **SEARCH**: while the menu is open, type to search names, categories, tags and descriptions
  (every word must match). Backspace edits; Escape clears the search, and a second Escape closes
  the menu. Clicking the search field clears it.
- The **Up** and **Down** arrow keys, `[` and `]`, and the arrows beside the display step through
  the presets the menu shows. The wheel scrolls the factory columns.
- **USER PRESETS**: your own, in the right-hand column. Hover one and click its **×** to delete
  it. **+ SAVE CURRENT...** (or **SAVE** in the rail) saves the sound; saving under a name you
  already have overwrites it.
- **Init Poly REV1** (the first preset) is the starting point: no cables, no LFO routes, the
  arpeggiator off.

A preset holds every dial, switch, cable, LFO and arpeggiator setting, the macros (their values
and assignments, in a `[macros]` table) and the OUTPUT drawer's settings. A factory preset never changes QUALITY; a user preset restores the QUALITY it was
saved with. A `*` after the name means you have changed the
sound since loading it. Loading a preset is safe while playing: the change reaches the audio
thread without allocating memory.

User presets are TOML files, one per preset (see [Where your files are](#where-your-files-are)),
in the same format as the factory file [`crates/if20-plugin/sounds/presets.toml`](crates/if20-plugin/sounds/presets.toml),
whose header documents it. You can copy them between computers, or write your own with a text
editor; a file that does not parse is skipped. Presets saved by 0.1.0 as JSON still load, and
saving one again writes its TOML file in its place. Projects saved with 0.1.0 open with the same
factory preset.

**COPY SOUND** and **PASTE SOUND** (in SETTINGS) put the sound on the clipboard as text, in the
user preset format with an `if20_sound = 1` line, and read one back: paste it into a message or
a forum post, and paste one from there into any IF-20. A paste is checked whole before anything
changes (every value in range, every name known); anything else on the clipboard is refused
with the reason in the preset display.

## Settings and skin packs

The preset menu's **SETTINGS** chip (or a right-click on the preset display) opens the settings
card. Click a line for its next choice, right-click for its previous one; Escape returns to the
presets.

- **THEME**: the skin pack the editor draws with. **IF-20** is the built-in panel. Skin packs
  are folders (or single `.ifskin` files) in the skins folder (below), in Idle Foundry's skin
  pack format: a `skin.toml` manifest, its licence and its assets. They are read as untrusted
  input: a pack for another plug-in, with a malformed manifest, or with a link, an executable or
  an over-large file in it, is refused. A pack may today set the ink of the preset display and
  menus:

  ```toml
  format = 1
  id = "org.example.night"
  name = "Night"
  version = "1.0.0"
  plugin = "if-20"
  license = "CC0-1.0"
  license_files = ["LICENSE.txt"]

  [[creators]]
  name = "Your name"
  role = "colours"

  [look]
  base = "default"   # the panel it dresses: the built-in one
  accent = "#40c0ff"
  ```

  The choice is kept in `settings.toml` for this computer, and every IF-20 on it (in any host,
  and the standalone application) uses it. If the chosen pack is removed or no longer passes its
  checks, the IF-20 draws the built-in panel and says **SKIN UNAVAILABLE: USING DEFAULT** in the
  preset display.
- **SCROLL**: **STANDARD** or **REVERSED (NATURAL)**, the direction the scroll wheel turns
  dials and depths, kept in `settings.toml` (`[input] reverse_scroll`).
- **COPY SOUND**, **PASTE SOUND** (above) and **MACROS** (see The instrument).
- **WHAT'S NEW**: this release's highlights. They also open by themselves the first time the
  editor opens after an update (once per new version, kept in `settings.toml` as
  `last_version_shown`); nothing is fetched for them.
- **UPDATES**: checks GitHub for a newer release when you click it (never by itself, never
  from the audio thread, giving up after twenty seconds), then offers its download.
- In the standalone application, **AGENTS** (below) and **AUDIO & MIDI**, the audio and MIDI
  devices.

## MIDI, MPE and MIDI Learn

- **Notes and velocity**: velocity is ignored by default, as on the original; the **Velocity
  Curve** and **Velocity Floor** parameters route it to the voice's level.
- **Pitch bend**: 2 semitones by default (**MIDI Bend Range**).
- **Mod wheel (CC 1)** moves the MS-20's modulation wheel; **channel pressure** lifts the
  low-pass cutoff; **CC 74** (timbre) can be routed as well.
- **MPE**: send the MPE Configuration Message (RPN 6) on channel 1 (lower zone) or 16 (upper
  zone) and each note takes its own pitch bend (48 semitones by default, or the zone's RPN 0),
  pressure and CC 74. Polyphonic aftertouch works on any channel.
- **Sustain (CC 64)**, **Reset All Controllers (CC 121)**, **All Sound Off (CC 120)** and
  **All Notes Off (CC 123)** are honoured; 120 and 123 release every note.
- **MIDI Learn**: right-click a dial or switch, then move a controller: it is bound. Right-click
  it again to cancel learning; Shift-right-click (or middle-click) removes its binding. Bindings
  are kept with the project.

## Standalone application

The installers include the IF-20 as a desktop application (`IF-20.app` on macOS, **IF-20** in
the Start menu on Windows, `if20-standalone` or its menu entry on Linux). It is the same
instrument and editor, with its own audio and MIDI:

- Open the settings card (**SETTINGS** in the preset menu, then **AUDIO & MIDI**) to choose the **output device** and
  its channels, the **audio input** (for the ESP; disabled by default) and its channels, the
  **sample rate**, the **buffer size** and the **MIDI channel**. A change is checked against the
  devices before it is used; the card's last line shows what is running.
- MIDI inputs are connected automatically.
- The settings and the instrument's state are kept between sessions in the application's
  session folder. `--state-dir DIR` uses another; `--no-devices` opens it without audio or MIDI
  hardware; `--help` lists the options.

On macOS the application asks for the microphone when you choose an audio input, since the
ESP processes it.

## AI agents (MCP)

The standalone application can be operated by an AI agent (Claude Code, Claude Desktop or any
MCP client), through plugin-kit's agent transport, as the CA-72 can. It is off until you allow
it: SETTINGS > **AGENTS: ALLOWED** (kept in `settings.toml`, `[agents] allow = true`). A plug-in
in a host never listens.

- There is no network listener: the application listens on a private local socket (only your
  user can open it) in a folder of the temporary directory (`IF20_AGENT_DIR` names another).
- The agent's client starts **`if20-mcp`**, installed beside the application
  (`IF-20.app/Contents/MacOS/if20-mcp`, `if20-mcp.exe` beside `IF-20.exe`, `if20-mcp` beside
  `if20-standalone`), which speaks MCP on its standard input and output. For Claude Code:
  `claude mcp add if-20 -- /path/to/if20-mcp`.
- Its tools read and set every parameter by id (by value or by the text the panel shows), list
  and load presets, and read the macros. The editor answers a few requests a frame, as the mouse
  would; the audio thread sees only parameters move, and nothing runs when no agent is
  connected.

## Where your files are

| | macOS | Windows | Linux |
|---|---|---|---|
| User presets | `~/Library/Application Support/Idle Foundry/IF-20/Presets` | `%APPDATA%\Idle Foundry\IF-20\Presets` | `~/.local/share/idle-foundry/if-20/presets` |
| Skin packs | `.../IF-20/Skins` | `...\IF-20\Skins` | `.../if-20/skins` |
| Settings | `.../IF-20/settings.toml` | `...\IF-20\settings.toml` | `.../if-20/settings.toml` |
| Standalone session | `.../IF-20/Standalone` | `...\IF-20\Standalone` | `.../if-20/standalone` |

On Linux `$XDG_DATA_HOME` replaces `~/.local/share` when it is set. The environment variables
`IF20_USER_PRESETS_DIR`, `IF20_SKINS_DIR`, `IF20_SETTINGS_FILE`, `IF20_STANDALONE_STATE_DIR`
and `IF20_AGENT_DIR` name other places.

## Building

You need Git, Python 3, Rust (the version in `rust-toolchain.toml` is installed by `rustup` on
first use), and CMake 3.27 or later with a C++17 compiler for the native wrappers. On Linux
install the X11, ALSA and JACK development packages (on Debian or Ubuntu:
`libx11-dev libx11-xcb-dev libxcb1-dev libxcb-icccm4-dev libxcursor-dev libxkbcommon-dev
libgl-dev libasound2-dev libjack-jackd2-dev`).

```sh
git clone https://github.com/idlefoundry/if-20.git
cd if-20
scripts/bundle.sh          # target/bundled/IF-20.clap and IF-20.vst3 (and IF-20.component on macOS)
scripts/standalone.sh      # the desktop application in target/bundled
scripts/package.sh         # the installer for this computer, in target/packages
```

`IF20_UNIVERSAL=1 scripts/bundle.sh` builds universal macOS bundles. On Linux,
`scripts/install-linux-clap.sh` copies the CLAP into `~/.clap`. [`packaging/README.md`](packaging/README.md)
covers the installers, signing and releases.

## Testing

Before the first Cargo command in a fresh checkout and after changing the plugin-kit pin or
patches, run the preparation step below. Use `python` on Windows. The bundle and standalone
scripts run it automatically. It stages the [wrapper sources and patches](third_party/README.md)
from Cargo's locked checkout without changing that checkout.

```sh
python3 scripts/prepare-deps.py
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p if20-plugin --features standalone-production --all-targets -- -D warnings
python3 scripts/notices.py --check
cargo test -p if20-plugin --release
```

The plug-in's tests include the real-time guarantees (`rt_process_alloc`, `rt_process_alloc_late`
and `factory_presets`: nothing allocated or freed on the audio thread, every factory preset
included; `pool_deadline`; `event_flood`), the 0.1.0 state compatibility (`state_v010`), and the
standalone application's smoke test (`standalone_smoke`, with the feature `standalone-production`).
The circuit crates' tests that need ngspice 47 skip without it unless `REQUIRE_NGSPICE=1` is set.
`.github/workflows/ci.yml` runs all of it on Linux for every pull request, and on macOS and
Windows on request; `release.yml` builds and installs the three installers.

## The repository

| Path | What |
|---|---|
| `crates/if20-plugin` | The plug-in, its editor, presets, skins and the standalone application |
| `crates/ms20` | The real-time voice derived from the circuit |
| `crates/ms20-circuit` | The transcription as data, and the device models from data sheets |
| `crates/ms20-lab` | Netlists from the transcription, ngspice runs, calibration and checks |
| `docs/` | The brief, every decision ([`docs/decisions.md`](docs/decisions.md)), the circuit by block, the calibration and the real-time work |
| `packaging/` | The installers and the release workflow's scripts |
| `scripts/` | Building, packaging, notices and validation |
| [plugin-kit](https://github.com/idlefoundry/plugin-kit) | The libraries every Idle Foundry plug-in shares, pinned at one revision in `Cargo.toml` |

## Licence and trademarks

Licensed under [`Apache-2.0`](LICENSE); brand, product marks,
and proprietary paid 4K `.ifskin` skin packs are governed by [`TRADEMARKS.md`](TRADEMARKS.md).
The third-party licences are in [`THIRD-PARTY-NOTICES.txt`](THIRD-PARTY-NOTICES.txt). Report
security problems as [`SECURITY.md`](SECURITY.md) says.

"Korg" and "MS-20" are trademarks of their owner. They are used here only to say which
instrument's circuit is modelled; Idle Foundry is not affiliated with or endorsed by Korg.
