# Clone recording session 3: measurements to settle the council's questions

The reference is the owner's Behringer K-2 MK II (D122), not an original MS-20.
Record serial number, warm-up, FILTER TYPE and VCA setting where accessible,
photos with each pointer on its mark, pitch and every fixed control. Calibrate
the DC input against a meter; retain unnormalised voltages, trigger and audio.
Use high-impedance DC scope probes at internal points identified on the clone's
own drawing. Name equivalent nodes rather than assume Korg designators match.

| Measurement | Where and how | Decision it settles |
| --- | --- | --- |
| VCO 2 saw, threshold and pulse at two pitches. | At 8 feet, hold C2 and C4 separately. Measure DC saw minimum, maximum and peak-to-peak at the pulse comparator's saw input (Korg C12/R61 node), and DC at the R70/R69-equivalent divider. Capture both plus the comparator or pulse output over at least 20 cycles; report peak-minus-threshold, pulse width in us and duty percent. Also record VCO 1 saw and VCO 2 pulse separately at LEVEL 5, with gain fixed. | D89/D94: divider threshold versus reset/saw amplitude and comparator response; whether the approved 20 kΩ option represents the clone. Two pitches separate a static threshold from slew and reset effects. This does not identify the original reset cards. |
| Each EG2 control alone across its dial. | Capture EG2 OUT in calibrated DC volts and the trigger at every mark 0 through 10. Attack: HOLD 0, SUSTAIN 10; decay: ATTACK 0, SUSTAIN 0; release: SUSTAIN 10 with long held notes; hold: other times 0, SUSTAIN 0, with a short gate; sustain: ATTACK/HOLD/DECAY 0, gate held. Leave sufficient time for each event to complete; record peak, plateau, delay and 10–90/90–10 times. Repeat marks 0, 5 and 10. | D121/A28: separate attack, decay and release laws, plus hold and sustain. Absolute peak and plateau settle D91's sustain-feed-versus-attack-threshold ambiguity and the clone's counterpart to D35. |
| Filter cutoff against every CUTOFF mark, both FILTER TYPE positions. | Drive a fixed, measured small-signal sweep. Measure HP and LP separately at marks 0 through 10, with both modulation depths 0 and PEAK 0, the other filter fully open. Save input/output voltage traces and the passband-relative -3 dB frequency; extend the sweep where needed or report a bound. Repeat marks 4, 6 and 8 at PEAK 7, measuring the resonant peak separately. Record any accessible cutoff-control DC voltage too. | D86/D87/D96/D97: range per mark and trim versus summing-resistor calibration; provisional KLM-307 PEAK trims. A panel law can be compared with the electrical response without moving the photographed marks. |
| VCA gain against EG2 voltage. | Feed a constant sine through the wide-open filters, VOLUME 10. Simultaneously measure the VCA signal input (Korg LP output equivalent), main output and its envelope input (EG2-to-VCA equivalent). Step EG2 SUSTAIN through every mark with the gate held; include gate-off leakage and a slow attack/release. Report AC gain as output/input at each measured DC voltage. Record each VCA mode separately if the clone exposes one; otherwise state the available topology. | D96/D97/D121: which VCA the clone uses, gain-law and selected-transistor uncertainty. Gain versus measured volts separates VCA behaviour from EG2's dial and level errors. It cannot uniquely identify reverse beta. |

The seventeen/eighteen-shunt keyboard question and the original Korg35/Q19
reverse betas require original topology or device evidence. These clone takes
may guide its calibrated sound but cannot settle those original-unit questions.
