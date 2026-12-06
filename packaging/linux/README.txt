IF-20 @VERSION@ for Linux (x86-64)
==================================
The IF-20 is a polyphonic stereo synthesizer derived from the Korg MS-20's circuit, as CLAP
and VST3 plug-ins. Idle Foundry Ltd., https://github.com/idlefoundry/if-20

Install
-------
For yourself (no administrator rights needed):

    ./install.sh

puts IF-20.clap in ~/.clap and IF-20.vst3 in ~/.vst3, where every CLAP and VST3 host
looks. Then rescan plug-ins in your host.

For every user of this computer (asks for your password through sudo):

    ./install.sh --system

uses /usr/lib/clap and /usr/lib/vst3 instead. ./install.sh --prefix /usr/local uses
/usr/local/lib/clap and /usr/local/lib/vst3; VST3 hosts search the latter, CLAP hosts only
when it is in the CLAP_PATH environment variable.

Installing again replaces an earlier version. The plug-ins need the X11 and OpenGL libraries
every desktop has (Debian and Ubuntu: libx11-6 libxcb1 libx11-xcb1 libgl1); install.sh
warns when one is missing.

Uninstall
---------
    ./uninstall.sh            (or ./uninstall.sh --system, --prefix DIR, as installed)

removes the plug-ins and their licences, and nothing else.

Licence
-------
The IF-20 is free software under the GNU General Public License, version 3 or later
(LICENSE.txt). THIRD-PARTY-NOTICES.txt and licenses/ hold the notices of the works it is
built with. Its source is at https://github.com/idlefoundry/if-20.
