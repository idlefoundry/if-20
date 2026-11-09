# The first quiet A/B of the optimisation round

Paced bench runs (`filters_hi2 cost PERIOD 2 4`) under the exclusive timing lock, alternated:
`base` is the accepted model (5d2339e); `best` the period start with the products by columns
(the working tree between 54cbe14 and 1c5a53c, before the column form was dropped for no
measured gain). Each log holds `uptime` before and after (load 1.2 to 8.5). Committed first in
1c5a53c under `final/`; kept here when that folder was reused.
