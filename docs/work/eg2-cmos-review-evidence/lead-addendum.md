# Lead's accepted-state addendum

The independent review did not inspect D65's full 431-column observation.
That retained rawfile includes eg2_attack_gate, eg2_decay_source and IC22's three
internal gate voltages. Its raw/deck/log hashes still match diagnostic.json.
The existing reader validates all 680 accepted rows and every finite column.
No new simulator run was made.

For the unchanged NMOS LEVEL 1 card, VTO is 1.5 V and TEMP equals model TNOM
at 25 C. GAMMA defaults to zero. The effective NMOS source is the channel
terminal at the lower potential. Thus the accepted node biases can be compared
with the card's threshold in both channel orientations. This is a bias-derived
classification, not a saved MOS1 region/limiter/current measurement.

Between 577.520359 and 578.051856 us, 61 accepted samples have both effective
gate-source biases below 1.5 V. At the accepted point immediately preceding the
first Newton-rejected attempt (578.046439 us), the two inferred biases are
-3.165583 V and 1.440219 V. This supplies the attack-channel bias missing from
the independent review's narrower trace; it supports H1 for the current card.
The final accepted point has the attack-pair effective bias just above threshold.

The inference does not establish all rejected MOS1 states or local admittance,
and gives no real MC14007 junction-capacitance value. A correction remains
unjustified. Do not infer the desired transient bias from external gate pins in
a standalone DC fixture: the recorded internal gates differ from those pins
because of the explicit input resistance and charge. A frozen-bias measurement
must preserve the recorded internal gates as well as the channel terminals.

accepted_cutoff.py reproduces the selected states and bias classification;
its two named offline tests cover channel orientation and invalid/missing input.
