# Mac recording setup, 6 November 2026

The owner confirmed K-2 MK II. Session priority is oscillators, filters, envelopes;
each short take stands alone so the evening can stop after any completed take.
The Mac is idlewile-macbook-3.local, user idlewile, macOS 27.0. The attached interface
is an 828ES at 48 kHz, with 28 CoreAudio inputs and 24 outputs. About 11 GiB is free.
No package, driver, firmware, plug-in or system-audio-default change was made.

Created a dedicated Ohr project at ~/Documents/MS20 Reference 2026-11-06 and rig
MS20 Capture 828ES (rig_1a1b2f7e5670000). The prior global rig selection was MacBook
Pro Speakers; no-remember selection chooses the MOTU for this capture setup. No
existing project, process or GUI session was closed. Desktop MS20 Record.command
runs a Terminal menu through the installed Ohr CLI. It needs no new build/install.

Fifteen raw mono returns are prepared: Analog 1 (CoreAudio 3), ADAT A 1 to 8
(inputs 11 to 18), ADAT B 1 to 6 (19 to 24). Monitoring and master are muted.
Notes go only to MOTU MIDI Out, channel 1. OSC/FILTER/ENV clips last 30/30/40 seconds.
The six required ES-6 returns and all patch/settings instructions are in recording.html.
ES-3 analogue outputs remain unpatched for tonight; a future calibrated-drive map
is documented separately. The source guide confirms separate V/oct and Hz/V jacks.
ES-6 mk3 DC blocking and actual optical cable/module assignments remain unverified.

The two-second preflight captured 15 takes, 96000 frames each, with zero xruns,
MIDI drops/late events and capture overruns. All returned exact digital silence;
TCC logs show microphone denial attributed to sshd-keygen-wrapper. A remotely
opened Terminal test also returned silence. This proves file plumbing, not input
signal readiness. Finder-launched Terminal permission and a real signal check are
required. Privacy settings were opened; no permission database was modified.

WAV inspection verifies mono float32/48 kHz, exact frames and finite samples;
truncation, wrong frame count and a NaN mutation were each rejected. The patterns live on separate MIDI tracks (overlapping clips on one track replace
one another in Ohr); all three prepared clips and their 4/1/3 notes were checked
present and muted at rest. Port resolution has no gaps/unmatched endpoints.
The menu checks hardware mapping, disk headroom and capture counters, retains
receipts and raw takes, and warns on a silent or clipped main-audio file.

The guide is published privately at the existing :8443 listening service, verified
with the existing audio from oma-laptop. Mac TLS succeeds using the Tailscale IP
with the correct hostname, but ordinary Mac DNS resolves public Funnel addresses
and fails at :8443; no DNS settings were changed. A desktop HTML copy is provided.
No synth capture or new listening preview exists. Readiness is pending the desktop
permission/input-level check and physical patching. No SPICE/model/solver change.
