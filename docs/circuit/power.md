# The standalone power supply

This page is being completed with the four measured supply cases. The source is
KLM-127 OLD PRODUCTION, service PDF page 4, printed page 3. The typed supply
retains the drawing's 1000 uF C23 and names the 10000 uF parts-list alternative.

<!-- generated power parts -->
| Part | Value or model | Nodes, in terminal order | Pins | Note |
|---|---|---|---|---|
| FUSE | 0.5 A fuse | power_mains_line, power_primary_fused |  | No designator printed. Primary protection is outside the ideal-secondary bench. |
| POWER SWITCH | Power switch | power_primary_fused, power_primary_feed |  | No designator or resistance printed. Primary switching is outside this bench. |
| TRANSFORMER | Centre-tapped transformer | power_primary_feed, power_mains_return, power_ac_a, 0, power_ac_b |  | No designator, turns ratio or secondary RMS voltage printed. Two opposed ideal sine sources drive its secondary boundary. |
| D16 | DRECTIFIER | power_ac_a, raw |  | 1S-1885 and 6 (SM-1-02) annotation is ambiguous; generic rectifier proxy. |
| D19 | DRECTIFIER | power_ac_b, raw |  | 1S-1885 and 6 (SM-1-02) annotation is ambiguous; generic rectifier proxy. |
| D15 | DRECTIFIER | power_raw_negative, power_ac_a |  | 1S-1885 and 6 (SM-1-02) annotation is ambiguous; generic rectifier proxy. |
| D18 | DRECTIFIER | power_raw_negative, power_ac_b |  | 1S-1885 and 6 (SM-1-02) annotation is ambiguous; generic rectifier proxy. |
| C23 | 1e-3 F | raw, 0 |  | 25 V. Drawing: 1000 uF; aggregate parts list: 10000 uF. Alternative is named. |
| C24 | 4.7e-4 F | 0, power_raw_negative |  | 25 V. Parts list confirms one 470 uF electrolytic. |
| IC16 | REG7815 | raw, 0, vp | 1,2,3 | Drawing: 7815; list: uPC14315. LM340 / LM7815 sheet proxy. |
| IC17 | REG7915 | power_raw_negative, 0, vn | 2,1,3 | Drawing: 7915; list: uA79M15. LM7915 sheet proxy. |
| C37 | 9.999999999999999e-6 F | vp, 0 |  | 16 V, as drawn. |
| C36 | 9.999999999999999e-6 F | 0, vn |  | 16 V, as drawn. |
| D40 | D1S1555 | 0, vp |  | Default drawing diode type 1S-1555; reverse-polarity clamp. |
| D41 | D1S1555 | vn, 0 |  | Default drawing diode type 1S-1555; reverse-polarity clamp. |
<!-- end generated power parts -->
