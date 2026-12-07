IF-20 @VERSION@ for Linux (x86-64)
==================================
The IF-20 is a polyphonic stereo synthesizer derived from the Korg MS-20's circuit, as CLAP
and VST3 plug-ins and as a desktop application that plays without a host. Idle Foundry Ltd.,
https://github.com/idlefoundry/if-20

Install
-------
For yourself (no administrator rights needed):

    ./install.sh

puts IF-20.clap in ~/.clap and IF-20.vst3 in ~/.vst3, where every CLAP and VST3 host
looks, and the application in ~/.local/bin with its menu entry and icon in ~/.local/share.
Then rescan plug-ins in your host, or open IF-20 from your applications menu.

For every user of this computer (asks for your password through sudo):

    ./install.sh --system

uses /usr/lib/clap, /usr/lib/vst3, /usr/bin and /usr/share instead. ./install.sh --prefix
/usr/local uses /usr/local/lib/clap, /usr/local/lib/vst3, /usr/local/bin and /usr/local/share;
VST3 hosts search the second, CLAP hosts the first only when it is in the CLAP_PATH environment
variable.

Installing again replaces an earlier version. The plug-ins and the application need the X11
and OpenGL libraries every desktop has, and the application ALSA's (Debian and Ubuntu:
libx11-6 libxcb1 libx11-xcb1 libgl1 libasound2); install.sh warns when one is missing.

The application
---------------
if20-standalone (IF-20 in the applications menu) opens the IF-20's editor in a window of its
own and plays through the system's default audio output and the first MIDI input it finds.
The output, the External Signal Processor's audio input (off until you choose one), the sample
rate, the buffer size and the MIDI inputs are chosen in the editor and kept, with the
instrument's state, in ~/.local/share/idle-foundry/if-20/standalone. if20-standalone --help
lists its options: --no-devices opens it without touching audio or MIDI hardware, and
--state-dir DIR keeps a session elsewhere.

if20-mcp, installed beside it, is the MCP bridge an AI agent's client starts to operate the
application once SETTINGS > AGENTS allows it (off by default; see the README).

Uninstall
---------
    ./uninstall.sh            (or ./uninstall.sh --system, --prefix DIR, as installed)

removes the plug-ins, the application, its menu entry and icon, and their licences, and
nothing else: presets and the application's session are kept.

Licence
-------
The IF-20 is free software under the GNU General Public License, version 3 or later
(LICENSE.txt). THIRD-PARTY-NOTICES.txt and licenses/ hold the notices of the works it is
built with. Its source is at https://github.com/idlefoundry/if-20.
