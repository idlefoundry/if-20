# Default note preview

| Note | How it was made and current status |
| --- | --- |
| Default key 24, factory trims from D55, both default sawtooth mixer levels, D28 held start, 0.5 s key hold and 1 s release | Planned chain settings are control L1, oscillators L3, filters L1 and output L1, with 100 kHz controls offset by 0.25 us and 1 MHz audio on omarchy with ngspice 47. Control and oscillators complete 1.570014 s. Export stopped because the required all-L1 whole-voice comparison misses the 58 ppm VCO period target. No WAV was made. |

The [report](../work/chain-note-report.md) and
[result index](../work/chain-note-evidence/chain-note-results.json) retain the
completed prefix, settings, hashes, CPU times and stop. The intended raw
export remains 96 kHz, 32-bit float, 1.0 = 1 V; the listening copy would remove
DC and apply 5 ms fades with the full release. Neither file exists.
