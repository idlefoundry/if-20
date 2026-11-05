"""Validate the delivered diagnostic artifacts, including their raw voltage scale."""
import array
import hashlib
import json
import math
from pathlib import Path
import struct
import sys
import unittest

ROOT = Path(__file__).resolve().parents[3] / 'preview/diagnostic-single-vco'


def samples(path):
    data = path.read_bytes()
    if data[:4] != b'RIFF' or data[8:12] != b'WAVE':
        raise ValueError('missing WAV')
    if struct.unpack_from('<I', data, 4)[0] != len(data) - 8:
        raise ValueError('short WAV')
    pos, chunks = 12, {}
    while pos < len(data):
        if pos + 8 > len(data):
            raise ValueError('short chunk header')
        tag, length = struct.unpack_from('<4sI', data, pos)
        if pos + 8 + length > len(data) or tag in chunks:
            raise ValueError('short or duplicate chunk')
        chunks[tag] = data[pos+8:pos+8+length]
        pos += 8 + length + length % 2
    if struct.unpack('<HHIIHH', chunks[b'fmt ']) != (3, 1, 96000, 384000, 4, 32):
        raise ValueError('unexpected audio format')
    result = array.array('f')
    result.frombytes(chunks[b'data'])
    if sys.byteorder != 'little':
        result.byteswap()
    if not result or not all(math.isfinite(v) for v in result):
        raise ValueError('empty or nonfinite audio')
    if struct.unpack('<I', chunks[b'fact'])[0] != len(result):
        raise ValueError('frame count mismatch')
    return result


class DeliveredWavTests(unittest.TestCase):
    def test_exported_wavs_match_json_and_have_finite_mono_float_samples(self):
        meta = json.loads((ROOT / 'diagnostic.json').read_text())
        raw = samples(ROOT / 'diagnostic-raw.wav')
        listen = samples(ROOT / 'diagnostic-listen.wav')
        self.assertEqual(len(raw), meta['raw_frames'])
        self.assertEqual(len(listen), meta['listening_frames'])
        self.assertEqual(len(raw)-len(listen), round(meta['listening_start_in_raw_seconds']*96000))
        self.assertEqual(listen[0], 0.)
        self.assertEqual(listen[-1], 0.)
        self.assertGreater(max(abs(v) for v in listen), 1e-6)
        self.assertFalse(meta['validated_reference'])
        self.assertFalse(meta['qualified_default_chain_preview'])
        self.assertFalse(meta['source_validation']['start_guard_passes'])
        self.assertFalse(meta['whole_comparison']['passes'])
        self.assertEqual(meta['new_transient_simulations'], 0)
        self.assertEqual(meta['format']['volts_per_sample_unit'], 1.)
        self.assertFalse(meta['format']['normalization'])
        for name, key in [('diagnostic-raw.wav', 'raw_sha256'), ('diagnostic-listen.wav', 'listening_sha256')]:
            self.assertEqual(hashlib.sha256((ROOT/name).read_bytes()).hexdigest(), meta[key])
        self.assertLess(sum(p.stat().st_size for p in ROOT.glob('*.wav')), 5_000_000)


if __name__ == '__main__':
    unittest.main()
