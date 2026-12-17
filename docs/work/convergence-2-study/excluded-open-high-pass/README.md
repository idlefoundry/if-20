# Excluded self-oscillating fixture

The initial self-oscillating fixture had high-pass cutoff 0. Factory 7-4 uses
cutoff 5 on both filters. These records are excluded from every comparison and
selection. The two completed runs have their original evidence; L3 was deliberately
terminated by exact PID 240039 after reading its command line in a separate command.
That cancellation is not a collapse or a convergence result. Other L3 cases were
allowed to finish normally before the runner stopped. Their unchanged decks are
reused in the corrected study. No part, card, trim or solver target changed.

| Rung | Original status | Child CPU s | Exit status |
| --- | --- | --- | --- |
| L0 | complete | 89.011 | 0 |
| L1 | complete | 101.339 | 0 |
| L3 | simulator-failure | 52.295 | 143 |

Excluded child CPU cost is 242.645 s on the Linux workstation.
