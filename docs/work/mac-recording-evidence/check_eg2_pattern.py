"""Verify the stored Mac capture pattern; no audio stream or MIDI output is opened."""
from fractions import Fraction
import json
from pathlib import Path
import tomllib
import unittest


class StoredPattern(unittest.TestCase):
    def test_stored_eg2_pattern_matches_declared_timing(self):
        root=Path.home()/'Documents/MS20 Reference 2026-11-06'
        meta=json.loads((root/'capture-setup.json').read_text())
        tracks=set()
        for mode,count in [('OSC',4),('FILTER',1),('ENV',3),('EG2',7)]:
            clip=tomllib.loads((root/'clips'/(meta[mode]['clip']+'.toml')).read_text())
            self.assertTrue(clip['mute'])
            self.assertEqual(len(clip['notes']),count)
            self.assertNotIn(clip['track'],tracks)
            tracks.add(clip['track'])
            if mode=='EG2':diagnostic=clip
        notes=sorted(diagnostic['notes'],key=lambda n:Fraction(n['position']))
        self.assertTrue(all(n['key']==60 and n['velocity']==.8 for n in notes))
        gaps=[(Fraction(b['position'])-Fraction(a['position'])-Fraction(a['duration']))/2 for a,b in zip(notes,notes[1:])]
        self.assertEqual(gaps[:3],[Fraction('.02'),Fraction('.2'),Fraction('2')])
        self.assertEqual(gaps[4],Fraction('.02'))
        self.assertTrue(all(g>0 for g in gaps))
        end=max(Fraction(n['position'])+Fraction(n['duration']) for n in notes)
        self.assertEqual((Fraction(diagnostic['length'])-end)/2,35)


if __name__=='__main__':unittest.main()
