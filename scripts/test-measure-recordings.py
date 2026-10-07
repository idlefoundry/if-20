#!/usr/bin/env python3
"""Fail-closed source, decoding, window-selection and tool tests, called by cargo."""
import csv
import hashlib
import importlib.util
import io
import math
from pathlib import Path
import tempfile
import unittest
import wave

SPEC = importlib.util.spec_from_file_location("recordings", Path(__file__).with_name("measure-recordings.py"))
RECORDINGS = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(RECORDINGS)


class RecordingDriverTests(unittest.TestCase):
    def sources(self, root):
        rows = []
        for i in range(6):
            data = ("source " + str(i)).encode()
            name = f"source-{i}.wav"
            (root/name).write_bytes(data)
            rows.append(dict(path=name,url="cached source",sha256=hashlib.sha256(data).hexdigest(),bytes=len(data),licence="test",note="test"))
        output = io.StringIO()
        writer = csv.DictWriter(output,fieldnames=list(rows[0]),delimiter="\t")
        writer.writeheader()
        writer.writerows(rows)
        return output.getvalue()

    def test_hash_and_size_mismatches_and_missing_sources_fail(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            manifest = self.sources(root)
            self.assertEqual(len(RECORDINGS.checked_sources(root,manifest)),6)
            (root/"source-5.wav").write_bytes(b"wrong hash")
            with self.assertRaisesRegex(ValueError,"Hash or size mismatch"):
                RECORDINGS.checked_sources(root,manifest)
            manifest = self.sources(root)
            self.assertRaises(ValueError, RECORDINGS.checked_sources,root,manifest.replace("\t8\t","\t9\t"))
            (root/"source-5.wav").unlink()
            self.assertRaises(FileNotFoundError,RECORDINGS.checked_sources,root,manifest)

    def test_all_hashes_are_checked_before_the_first_decode_or_tool(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            manifest = self.sources(root)
            (root/"docs/circuit/sources").mkdir(parents=True)
            (root/"docs/circuit/sources/recordings.tsv").write_text(manifest)
            (root/"source-5.wav").write_bytes(b"wrong hash")
            original = RECORDINGS.ROOT
            try:
                RECORDINGS.ROOT = root
                # Earlier files are not valid WAVs and the binary is missing; neither is reached.
                with self.assertRaisesRegex(ValueError,"source-5.wav"):
                    RECORDINGS.generate(root/"missing-binary",root)
            finally:
                RECORDINGS.ROOT = original

    def test_short_truncated_or_stereo_wavs_fail(self):
        def wav(frames, channels=1):
            data = io.BytesIO()
            with wave.open(data,"wb") as writer:
                writer.setparams((channels,2,44100,frames,"NONE","not compressed"))
                writer.writeframes(b"\x01\0" * frames * channels)
            return data.getvalue()
        self.assertRaises(ValueError,RECORDINGS.decode,wav(4))
        self.assertRaises(ValueError,RECORDINGS.decode,wav(100)[:-4])
        self.assertRaises(ValueError,RECORDINGS.decode,wav(100,2))
        self.assertEqual(len(RECORDINGS.decode(wav(100))[1]),100)

    def test_a_narrow_pulse_is_one_note_despite_empty_rms_blocks(self):
        rate = 44100
        samples = []
        for i in range(round(6.4*rate)):
            t = i/rate
            position = t % 1.6
            on = 0.1 <= position < 1.4
            samples.append(1. if on and (t*32.5)%1 < 0.02 else 0.0002)
        windows = RECORDINGS.note_windows(samples,rate)
        self.assertEqual(len(windows),4)
        self.assertTrue(all(b-a>0.9 for a,b in windows))

    def test_missing_lab_binary_and_nonfinite_or_short_requests_fail(self):
        with tempfile.TemporaryDirectory() as temporary:
            self.assertRaises(FileNotFoundError,RECORDINGS.measure,Path(temporary)/"missing-binary",[1.,-1.]*32,44100,"noise")
        self.assertRaises(ValueError,RECORDINGS.measure,Path("missing-binary"),[math.nan]*100,44100,"noise")
        self.assertRaises(ValueError,RECORDINGS.cut,[1.]*20,44100,0,1)
        self.assertRaises(ValueError,RECORDINGS.duty_summary,[{"positive_duty":0.5}]*4)

    def test_generated_tables_cannot_silently_lose_their_markers(self):
        self.assertRaises(ValueError,RECORDINGS.document_with_tables,"missing markers","tables")
        document = RECORDINGS.BEGIN+"\nold tables\n"+RECORDINGS.END
        updated = RECORDINGS.document_with_tables(document,"new tables\n")
        self.assertIn("new tables",updated)
        self.assertNotIn("old tables",updated)


if __name__ == "__main__":
    unittest.main()
