"""Read the retained failed L1 comparison; launch no simulation."""
import hashlib
import json
import math
import mmap
from pathlib import Path
import re
import statistics
import struct

ROOT = Path(__file__).resolve().parent
COMPARISON = json.loads((ROOT / 'l1-oscillators-against-whole-L1-oscillators.json').read_text())
START, END = COMPARISON['steady_window_seconds']
FIELDS = ['v(vco1_cv)', 'v(exp_control)', 'v(vco1_ramp)', 'v(vco2_ramp)']


def load(label):
    path = ROOT / 'cache' / label / 'plot0.raw'
    record = json.loads((ROOT / (label + '.json')).read_text())
    with path.open('rb') as stream:
        assert hashlib.file_digest(stream, 'sha256').hexdigest() == record['raw_sha256']
    result = {'time': [], **{name: [] for name in FIELDS}}
    with path.open('rb') as stream, mmap.mmap(stream.fileno(), 0, access=mmap.ACCESS_READ) as raw:
        offset = raw.find(b'Binary:\n') + len(b'Binary:\n')
        assert offset > len(b'Binary:\n')
        header = raw[:offset].decode()
        variables = int(re.search(r'No\. Variables:\s*(\d+)', header)[1])
        points = int(re.search(r'No\. Points:\s*(\d+)', header)[1])
        assert len(raw) - offset == 8 * variables * points
        names = [line.split()[1] for line in header.split('Variables:\n', 1)[1].splitlines() if line.strip() and not line.startswith('Binary:')]
        assert len(names) == variables and names[0] == 'time'
        indices = [names.index(name) for name in ['time', *FIELDS]]
        previous = -1.
        for point in range(points):
            row = struct.unpack_from('<' + str(variables) + 'd', raw, offset + point * variables * 8)
            assert row[0] > previous and all(math.isfinite(row[i]) for i in indices)
            previous = row[0]
            for key, index in zip(result, indices):
                result[key].append(row[index])
            if row[0] > END:
                break
    assert result['time'][0] == 0. and result['time'][-1] > END
    return result


def pitch(trace, name):
    rows = [(t, y) for t, y in zip(trace['time'], trace[name]) if START <= t <= END]
    level = (min(y for _, y in rows) + max(y for _, y in rows)) / 2
    crossings = [ta + (tb-ta)*(level-ya)/(yb-ya)
                 for (ta, ya), (tb, yb) in zip(rows, rows[1:]) if ya < level <= yb]
    periods = [b-a for a, b in zip(crossings, crossings[1:])]
    assert len(periods) >= 5 and all(math.isfinite(p) and p > 0 for p in periods)
    mean = sum(periods)/len(periods)
    return {'mean_period_seconds': mean, 'frequency_hz': 1/mean,
            'periods_seconds': periods, 'cycles': len(periods),
            'maximum_relative_period_spread': max(abs(p/mean-1) for p in periods),
            'rms_period_spread_ppm': statistics.pstdev(periods)/mean*1e6,
            'maximum_cycle_to_cycle_change': max(abs(b/a-1) for a,b in zip(periods,periods[1:]))}


def voltage_errors(model, whole, start, end):
    times = sorted({start, end, *[t for t in model['time'] if start <= t <= end],
                    *[t for t in whole['time'] if start <= t <= end]})
    indices = [0, 0]
    maxima = {'vco1_cv_volts': 0., 'exp_control_volts': 0., 'cv_equivalent_period_ppm': 0., 'exp_equivalent_period_ppm': 0.}
    positive_cv = True
    for time in times:
        values = []
        for index, trace in enumerate([model, whole]):
            ts = trace['time']
            while indices[index]+1 < len(ts)-1 and ts[indices[index]+1] <= time:
                indices[index] += 1
            k = indices[index]
            fraction = (time-ts[k])/(ts[k+1]-ts[k])
            assert -1e-12 <= fraction <= 1+1e-12
            values.append([trace[node][k]+fraction*(trace[node][k+1]-trace[node][k])
                           for node in FIELDS[:2]])
        (cv, exp), (actual_cv, actual_exp) = values
        positive_cv &= cv > 0. and actual_cv > 0.
        delta = abs(actual_exp-exp)
        maxima['vco1_cv_volts'] = max(maxima['vco1_cv_volts'], abs(actual_cv-cv))
        maxima['exp_control_volts'] = max(maxima['exp_control_volts'], delta)
        if cv > 0. and actual_cv > 0.:
            maxima['cv_equivalent_period_ppm'] = max(maxima['cv_equivalent_period_ppm'], abs(actual_cv/cv-1)*1e6)
        maxima['exp_equivalent_period_ppm'] = max(maxima['exp_equivalent_period_ppm'], math.expm1(delta/0.02569257912108585)*1e6)
    if not positive_cv:
        maxima['cv_equivalent_period_ppm'] = None
    return {'window_seconds': [start, end], 'union_knots': len(times), 'positive_cv_throughout': positive_cv, 'method': 'Maximum difference at the union of both native piecewise-linear timelines. CV period projection is undefined while either startup CV is nonpositive.', **maxima}


model, whole = load('l1-oscillators'), load('whole-L1')
readings = {}
for key, trace, reference in [('chain', model, 'first'), ('whole', whole, 'second')]:
    readings[key] = {}
    for index, node in enumerate(['v(vco1_ramp)', 'v(vco2_ramp)']):
        reading = pitch(trace, node)
        expected = COMPARISON['outputs']['oscillators'][reference]['periods_seconds'][index]
        assert abs(reading['mean_period_seconds']/expected-1) < 1e-10
        readings[key][node] = reading
report = {'machine': 'lab-linux', 'no_simulation_launched': True, 'window_seconds': [START, END],
          'native_period_readings': readings,
          'native_input_errors_steady': voltage_errors(model, whole, START, END),
          'native_input_errors_prefix': voltage_errors(model, whole, 0., END),
          'initial_inputs': {label:{node:trace[node][0] for node in FIELDS[:2]} for label,trace in [('chain',model),('whole',whole)]},
          'interpretation': 'The required VCO period errors exceed 58 ppm. Native cycle variation and the complete represented input-voltage differences are reported separately; they do not isolate an electrical load error from L1 solver and startup-phase effects.'}
(ROOT / 'prefix-native-diagnostic.json').write_text(json.dumps(report, indent=2, allow_nan=False)+'\n')
for key, nodes in readings.items():
    print(key, {node: {k:v for k,v in reading.items() if k != 'periods_seconds'} for node,reading in nodes.items()})
print(report['native_input_errors_steady'])
print(report['native_input_errors_prefix'])
