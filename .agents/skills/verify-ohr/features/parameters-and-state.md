# Automate parameters and recall state

## Sub-features

- Read the host parameter list and Quality labels.
- Change cutoff and switch filter revision, sync and FM during rendering.
- Save and reload state through the host.

## How to get to it (user POV)

Open Ohr's parameter list in a CLAP host. Automate LPF Cutoff on a playing track, switch Filter Type, VCO Sync and VCO FM, and save and reopen the project to exercise host recall.

## Driving it with smoke_clap

Run the common CLAP recipe. Confirm the parameter count and default values in the log. Clean completion includes the assertions that Quality defaults to 0, exposes values 0 and 1 as LO and HI, and that lowering cutoff changes the rendered peak. Retain the `REV 2 + SYNC + FM live hot-swap peak` and `CLAP_EXT_STATE round-trip OK` lines. The harness asserts that the saved stream contains the persistent editor, patch, MIDI map and Quality fields and that reloading succeeds.

## Gotchas

This drive exercises the host state stream in memory. A verification of specific recalled control values or DAW project persistence needs a disposable host project with a before-and-after comparison.
