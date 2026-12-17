# Lead review of D74 qualification

Reviewed f5c4918 on the Linux workstation, 2026-11-05. The five retained check logs and seven
reviewed-input hashes match. The eleven Python tests pass again, rehashing the
sources, tool, decks and native outputs and recalculating both failed matrices.
No new simulator invocation occurred. The unchanged default library excludes both
candidate constants; the explicit example test enforces this separation.

Accept the implementation and evidence, without adopting the candidate. Its six
cases meet the declared hard limits but fail 74 typical-anchor gates in total.
These typical intervals are our frozen reproduction targets, not manufacturer
manufacturing guarantees. They must not be described as guaranteed specifications.
The report's channel-law conclusion is narrowed to the evaluated KP/Cin candidate.
The source-edge correction is valid: the deck already used the documented edge.
The propagation table/formula conflict remains a source limitation.

An offline bound explains why simply retuning the same channel is unpromising.
For the rail-driven, linear-region LEVEL 1 channel, ignoring tiny clamp leakage,
I = beta * d * (VDD - t - d/2) * (1 + lambda*d).
At 5 V d = 0.4 V; at 15 V d = 1.5 V. With t >= 0 and lambda >= 0,
the 15 V / 5 V current ratio is at least 21.375 / 1.92 = 11.1328125.
The ratio increases with t while both points are linear; saturation of the 5 V
point at t >= 4.6 V only increases it further, until that channel turns off.
The frozen MC14007 intervals allow at most 10.5 / 0.95 = 11.0526316;
MC14069 allows at most 8.85 / 0.875 = 10.1142857. Thus changing only beta,
a nonnegative threshold and nonnegative lambda cannot meet both intervals.
This bound concerns the restricted constant channel law and these reproduction
targets. It does not rule out all MOS1 networks, prove the sheet internally
inconsistent, identify a replacement law or establish vintage-die behaviour.
Input capacitance and terminal charge cannot repair this DC mismatch.

The frozen shared-node conductance and zero local AC capacitance remain model
properties. Their real-device counterparts and transient causality are unproved.
The stop ledger remains latched; no second candidate or joined run is commissioned.
The next useful scope is an offline source/model review: establish a channel law
that can explain the independent drive/transfer data, assess which typical targets
are mutually interpretable, and list the terminal-charge evidence still needed.
Any proposed native work needs a new concrete brief after that review. Do not
widen existing gates or add a capacitor to make the joined circuit converge.
