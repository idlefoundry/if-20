"""Read the single collapsed artifact; no simulation or waveform export."""
import importlib.util
from pathlib import Path
import re
import struct

spec = importlib.util.spec_from_file_location('joined', Path(__file__).with_name('run.py'))
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)
p = m.prior


def audit():
    version = p.tool_version()
    root = m.ROOT
    label = 'joined-L3'
    f = p.read(root / (label + '-fixture.json'))
    record = p.read(root / (label + '.json'))
    p.check(record['status'] == 'collapsed', 'requires the recorded collapse')
    work = root / 'cache' / label
    for file, key in [('circuit.cir', 'executable_deck_sha256'), ('plot0.raw', 'raw_sha256'), ('ngspice.log', 'log_sha256')]:
        p.check(p.digest(work / file) == record[key], 'changed failure ' + file)
    p.check(f['executable_deck_sha256'] == record['executable_deck_sha256'], 'fixture deck changed')
    deck = (work / 'circuit.cir').read_text()
    nodes = p.saved_nodes(deck)
    trace, summary = p.raw(work / 'plot0.raw', record['raw']['reached_seconds'], f['maximum_step_seconds'], nodes)
    blob = (work / 'plot0.raw').read_bytes()
    header, binary = blob.split(b'Binary:\n', 1)
    names = [l.split()[1].lower() for l in header.decode().split('Variables:\n', 1)[1].splitlines() if l.strip()]
    row = struct.Struct('<' + str(len(names)) + 'd')
    initial = dict(zip(names, row.unpack_from(binary, 0)))
    final = dict(zip(names, row.unpack_from(binary, len(binary)-row.size)))
    log = (work / 'ngspice.log').read_text()
    collapse = re.search(r'Timestep too small; time = ([^,]+), timestep = ([^:]+): trouble with (.+)', log)
    p.check(collapse is not None, 'missing native collapse')
    unavailable = {'passes': False, 'reason': 'Native collapse at 0.578052 ms precedes the 20 ms held check, 70.014 ms readiness deadline and 130.014 ms measurement window.'}
    result = {'tool': version, 'machine': 'lab-linux', 'record': record, 'partial_raw_validation': summary,
        'operating_point': p.operating_point(log), 'all_initial_saved_values': initial,
        'all_final_saved_values': final, 'key_sources': [l for l in deck.splitlines() if l.startswith('v_note_')],
        'fixture_inventory': f['inventory'], 'native_readiness': unavailable,
        'requested_measurements': {'available': False, 'periods': None, 'harmonics': None, 'aligned_residual': None,
            'control_timings': None, 'cycle_sequences': None, 'alignment_scale': None, 'alignment_offset': None,
            'unaligned_diagnostic': None, 'reason': unavailable['reason']},
        'conclusion': 'The joined circuit does not complete. There is no split comparison and no isolated electrical boundary or waveform feature. The reported trouble device is not proof of cause. No remaining case is authorized after this collapse.'}
    p.save(root / 'joined-L3-validation.json', unavailable)
    p.save(root / 'failure-audit.json', result)
    m.analyse()


if __name__ == '__main__':
    audit()
