# Activate the instrument

## Sub-features

- Discover the CLAP descriptor, instantiate Ohr, and activate its audio processor.
- Start processing, receive audio from a note, and release the instance.

## How to get to it (user POV)

Insert Ohr on an instrument track in a CLAP-capable host and play a note. Removing the instrument closes the instance.

## Driving it with smoke_clap

Use the CLAP Launch, Doctor and Drive blocks. Confirm one descriptor, successful initialization and activation, a first-audio line, and the clean completion marker. The harness stops processing, deactivates, destroys the instance, and unloads the library before that marker.

## Gotchas

The harness activates at 48 kHz and probes embedded GUI support without opening an editor. Other sample rates, editor interaction, VST3 and DAW project integration need their respective hosts. Use the local build path so discovery cannot pick up a previously installed copy.
