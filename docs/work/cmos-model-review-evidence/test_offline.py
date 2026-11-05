"""Offline tests: python3 -I -m unittest test_offline (run in this directory).

Witnesses tie the arithmetic to retained native D74 results; rejection tests cover
nonfinite, short and malformed input. No simulator is invoked.
"""
import json
import math
import os
import unittest

import offline_constraints as oc
import pdf_paths as pp
import fig34_curves as fc

HERE = os.path.dirname(os.path.abspath(__file__))
EVID = os.path.join(HERE, "..", "cmos-qualification-evidence")


def retained(name, case, label):
    with open(os.path.join(EVID, name)) as f:
        d = json.load(f)
    for r in d["results"]:
        if r["label"] == case:
            for g in r["gates"]:
                if g["label"] == label:
                    return g["value"]
    raise KeyError(label)


class Witness(unittest.TestCase):
    def test_level1_reproduces_retained_candidate_drive(self):
        kp = 0.010 / 19.411875
        for case, vdd, d in (("4007-5", 5.0, 0.4), ("4007-10", 10.0, 0.5), ("4007-15", 15.0, 1.5)):
            got = oc.level1(kp, 1.5, 0.01, vdd, d)
            want = retained("candidate1.json", case, "sink_drive_typical")
            self.assertAlmostEqual(got / want, 1.0, delta=1e-4)

    def test_inverter_reproduces_retained_transfer(self):
        for case, vdd in (("4007-10", 10.0), ("4007-15", 15.0)):
            got = oc.inverter_vout(0.45 * vdd, vdd, 1.5, 1.5, 1.0, 1.0, 0.01)
            want = retained("baseline.json", case, "pair0_vil_typical")
            self.assertAlmostEqual(got, want, delta=2e-3)

    def test_lead_bound_numbers(self):
        b = oc.lead_bound()
        self.assertEqual(b["ratio_at_t0_lambda0"], 21.375 / 1.92)
        self.assertTrue(b["monotone_in_t"])
        self.assertGreater(b["min_ratio_grid"], b["mc14007_max_allowed"])

    def test_series_resistance_escapes_restricted_bound(self):
        fam = oc.series_family(oc.MC14007, where="rs")
        self.assertTrue(any(m["r_ohm"] > 0 for m in fam))
        self.assertFalse(any(m["r_ohm"] == 0 for m in fam))


class Rejection(unittest.TestCase):
    def test_nonfinite(self):
        for bad in (math.nan, math.inf, -math.inf, "1"):
            with self.assertRaises(ValueError):
                oc.level1(1.0, bad, 0.0, 5.0, 0.4)
            with self.assertRaises(ValueError):
                oc.beta_required(1.0, 0.0, 0.0, 0.0, 5.0, 0.4, bad)

    def test_nonpositive_target(self):
        with self.assertRaises(ValueError):
            oc.beta_required(1.0, 0.0, 0.0, 0.0, 5.0, 0.4, 0.0)

    def test_pdf_stream_rejects_nonfinite_and_short(self):
        with self.assertRaises(ValueError):
            pp.paths("q 1 0 0 nan 0 0 cm 0 0 m 1 1 l S Q")
        with self.assertRaises(ValueError):
            pp.paths("q 1 0 cm Q")
        with self.assertRaises(ValueError):
            pp.paths("q 0 0 m 1 1 l S")

    def test_figure_map_rejects_nonfinite(self):
        with self.assertRaises(ValueError):
            fc.to_eng("sink", math.nan, 200.0)

    def test_graph_table_rejects_missing_curve(self):
        with self.assertRaises(KeyError):
            oc.graph_vs_table({"sink": {"probes": {}}, "source": {"probes": {}}})


if __name__ == "__main__":
    unittest.main()
