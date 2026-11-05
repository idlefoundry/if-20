# Frozen source targets and device matrix

Parent is 3a369f3; D74 authorizes this protocol. Sources are the hash-pinned
ON Semiconductor July/August 2014 revision 11 sheets, not vintage Motorola die
evidence. Pages 1 to 4 of MC14007 and 1 to 3 of MC14069 were read as complete
rendered pages, including units and notes. The TI proxy sheets retain their own
tests and provenance. Raw sources, rendered pages and native files stay private.

| Source and condition, 25 C, VSS 0 V | Target at VDD 5 / 10 / 15 V | Enforcement |
|---|---|---|
| Both page 3, unloaded rail outputs. | VOL <= 0.05 V; VOH >= VDD - 0.05 V. | Each array pair and inverter, including rail endpoints in the transfer sweep. |
| Both page 3, VIL/VIH. | Guaranteed 1/4, 2/8, 2.5/12.5 V at VO 0.9/0.1 VDD; typical 0.45/0.55 VDD. | DC transfer at each boundary; no invented output load. |
| MC14007 page 3, sink/source near rail. | 1.0 / 2.5 / 10 mA typical, minima 0.51 / 1.3 / 3.4 mA, at 0.4 / 0.5 / 1.5 V from rail. | Forced-output OP, rail input; both signs separately. |
| MC14069 page 3, same conditions. | 0.88 / 2.25 / 8.8 mA typical; same minima. | Same OP protocol. |
| Both page 3, source at VDD 5 V, VO 2.5 V. | MC14007 5.0 mA, MC14069 4.2 mA typical; 2.4 mA minimum. | Additional source OP point, no extrapolated curve points. |
| Both page 3, input at 0 V. | Cin 5.0 pF typical, 7.5 pF maximum. Iin <= 0.1 microampere at 15 V. | 1 MHz AC pin admittance (frequency is a protocol assumption); leakage at both rail endpoints. |
| Both page 3, package quiescent current. | IDD <= 0.25 / 0.5 / 1 microampere; typical 0.0005 / 0.0010 / 0.0015 microampere. | Three array pairs or six inverters held low; maximum is a gate, typical is recorded only because no off-state leakage law is identifiable. |
| MC14007 page 4, inverter, CL 50 pF. | Rise 90/45/35 ns, max 180/90/70; fall 75/40/30, max 150/80/60; both delays 60/30/25, max 125/75/55. | Each pair separately; 10 to 90 percent output times and 50 percent input/output delays. |
| MC14069 page 2 figure 3 and page 3, CL 50 pF. | Rise/fall 100/50/40 ns, max 200/100/80; delays 65/40/30 ns, max 125/75/55. | Same switching measurements. Input 20 ns from 10 to 90 percent means a 25 ns linear full swing. |
| Both page 3 notes 3/4, CL 50 pF, typical IT per gate. | MC14007 0.7/1.4/2.2; MC14069 0.3/0.6/0.9 microampere/kHz plus IDD/6. | Record one active gate at 1 MHz, others grounded. Edge/frequency are not specified by this formula; do not claim an exact typical-current gate. |

Published hard bounds are not widened. Typical drive intervals use half the last
printed digit (0.05/0.05/0.5 mA for MC14007, 0.005/0.005/0.05 mA for MC14069;
0.05 mA for the extra 5 V source point). Cin uses 0.05 pF. Timing uses 0.5 ns,
the precision of the tabulated integer values. These are reproduction intervals,
not manufacturing tolerances. No allowance is added after native measurements.
MC14007's 5 V tPLH formula evaluates to 110 ns but its table says 60 ns: retain
both, gate the tabulated value and report the conflict. Its sheet omits an input
edge: the MC14069 figure's edge is an explicit fixture assumption for MC14007.
Dynamic current, quiescent typical and this missing condition cannot qualify a
real die. Typical switching failure remains a candidate qualification failure.

One matrix contains six decks: each family at 5, 10 and 15 V. Every deck has OP,
one 1 MHz AC point, DC input sweep at 0.01 V, and one 3.1 us transient at a
0.25 ns maximum step. Switching begins at 100 ns and repeats every 1 us; measure
the second complete cycle. Three separate array packages exercise each pair
with the other inputs grounded and outputs open. The inverter package is six
copies only for the package IDD measurement. All native vectors must be finite,
complete and reach the declared endpoint. Gear 2, reltol 1e-4, trtol 1 are fixed.
No changing the voice solver, physical values or calibration is authorized.
The 15 V array deck also reproduces D72's independently frozen internal-gate and
channel biases, including the actual pins 5/9 stack; OP/AC verifies every bias
within 1 nV and reports signed shared-port conductance and capacitance. This is
an assumption diagnostic, with no invented real-charge target.

The ledger reserves baseline once, at most two committed candidate matrices and
one conditional joined run. Native cases are keyed by full deck, card, source,
tool executable/version and machine hashes. Complete caches are revalidated;
incomplete or changed entries fail without retry. Every invocation is reserved
before launch. The joined reservation is unavailable unless every source gate
passes and a separate choice/deck-difference proof has been committed.

Cin constrains aggregate input loading, not local diffusion charge. Drive points
constrain combinations of KP, VTO and LAMBDA; they do not separately identify
geometry, body effect, junction area/perimeter or capacitance. Switching/load
intercepts contain the input edge and channel dynamics, not an isolated capacitor.
Retain VTO 1.5 V, LAMBDA 0.01, GAMMA 0, zero junction charge, 1 kOhm input
resistance, protection diode assumptions and inverter Cout 3 pF as generic.
No MC output clamp is removed: the page 1 warning does not identify its two
unprotected outputs. MC14069 page 1 says triple input protection whereas page 2
says double; neither supplies the TI proxy's full protection network parameters.

Eventual global adoption would affect EG1 IC19, EG2 IC22, all six EG2 IC23 gates,
and all six ESP IC4 gates. Keyboard uses different devices and is excluded.
No candidate enters the default library or these instances. A conditional joined
case could select only EG2 IC22/IC23; other devices remain byte-identical.
