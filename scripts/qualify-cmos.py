#!/usr/bin/env python3
"""D74's frozen matrix, with durable allowances and no convergence-driven search."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import re
import resource
import struct
import subprocess
import tempfile
import time
import unittest
from unittest import mock

REPO = Path(__file__).resolve().parents[1]
CACHE = Path.home() / '.cache/ms20-cmos-qualification'
EVIDENCE = REPO / 'docs/work/cmos-qualification-evidence'
PROTOCOL = REPO / 'docs/work/cmos-qualification-protocol.md'
SOURCES = ('mc14007ub-onsemi.pdf', 'mc14069ub-onsemi.pdf', 'cd4007ub.pdf', 'cd4069ub.pdf')
MATRIX = tuple((family, supply) for family in ('4007', '4069') for supply in (5, 10, 15))


def require(ok, message):
    if not ok:
        raise ValueError(message)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def digest(path):
    return sha(path.read_bytes())


def save(path, value):
    path.write_text(json.dumps(value, indent=2, allow_nan=False) + '\n')


def source_hashes():
    manifest = dict(line.split('\t', 3)[0:3:2] for line in
                    (REPO / 'docs/circuit/sources/manifest.tsv').read_text().splitlines()
                    if line and not line.startswith('#'))
    result = {}
    for name in SOURCES:
        result[name] = digest(Path.home() / '.cache/ms20-sources' / name)
        require(result[name] == manifest[name], 'source changed: ' + name)
    return result


def raw(path):
    data = path.read_bytes()
    marker = b'Binary:\n'
    require(marker in data, 'missing binary raw header')
    head, body = data.split(marker, 1)
    header = head.decode('ascii')
    dims = [re.search(pattern, header) for pattern in
            (r'No\. Variables:\s*(\d+)', r'No\. Points:\s*(\d+)')]
    require(all(dims), 'missing raw dimensions')
    width, count = [int(match[1]) for match in dims]
    require(width > 0 and count > 0 and 'Variables:\n' in header, 'empty raw data')
    names = [line.split()[1].lower() for line in header.split('Variables:\n')[1].splitlines() if line.strip()]
    require(len(names) == width and len(set(names)) == width, 'wrong variable inventory')
    complex_data = 'Flags: complex' in header
    require(complex_data or 'Flags: real' in header, 'unknown raw flags')
    stride = width * (2 if complex_data else 1)
    require(len(body) == count * stride * 8, 'short or extra raw data')
    values = struct.unpack('<' + str(count * stride) + 'd', body)
    require(all(math.isfinite(v) for v in values), 'nonfinite raw data')
    columns = {}
    for j, name in enumerate(names):
        columns[name] = [complex(values[i * stride + 2*j], values[i * stride + 2*j + 1])
                         if complex_data else values[i * stride + j] for i in range(count)]
    return columns


def vec(plot, name, count=None):
    require(name in plot, 'missing vector ' + name)
    result = plot[name]
    require(result and (count is None or len(result) == count), 'short vector ' + name)
    require(all(math.isfinite(v.real) and math.isfinite(v.imag) for v in result), 'nonfinite vector')
    return result


def scalar(plot, name):
    value = vec(plot, name, 1)[0]
    require(not isinstance(value, complex), 'expected real OP')
    return value


def gate(label, value, low, high):
    require(all(math.isfinite(v) for v in (value, low, high)) and low <= high, 'invalid gate')
    return dict(label=label, value=value, low=low, high=high, passed=low <= value <= high)


def crossing(times, values, level, rising, start, end):
    require(len(times) == len(values) and len(times) >= 2, 'short crossing input')
    require(all(math.isfinite(x) for x in times + values), 'nonfinite crossing input')
    require(all(b > a for a, b in zip(times, times[1:])), 'nonmonotone time')
    hits = []
    for i in range(1, len(times)):
        a, b = values[i-1], values[i]
        if times[i-1] >= start and times[i] <= end and ((a < level <= b) if rising else (a > level >= b)):
            hits.append(times[i-1] + (times[i]-times[i-1]) * (level-a)/(b-a))
    require(len(hits) == 1, 'missing or ambiguous crossing')
    return hits[0]


def integral(times, values, start, end):
    require(len(times) == len(values) and len(times) >= 2, 'short integration input')
    require(all(math.isfinite(x) for x in times + values), 'nonfinite integration input')
    require(times[0] <= start < end <= times[-1], 'incomplete integration interval')
    total = 0.0
    for i in range(1, len(times)):
        a, b = times[i-1:i+1]
        require(b > a, 'nonmonotone integration time')
        left, right = max(a, start), min(b, end)
        if right > left:
            slope = (values[i]-values[i-1])/(b-a)
            total += (right-left)*(values[i-1]+slope*(left-a)+values[i-1]+slope*(right-a))/2
    return total/(end-start)


def instance(family, name, label, pin, output, pair=0, vp='vp'):
    if family == '4069':
        return f'X{label} {pin} {output} {vp} 0 {name}\n'
    # Page 2: pair A (6/8/13), B (3/1/2/4/5), C (10/9/11/12).
    pins = [f'{label}u1', vp, '0', '0', f'{label}u5', '0', '0',
            f'{label}u8', '0', '0', vp, f'{label}u12', f'{label}u13', vp]
    for index in ((5,), (2,), (9,))[pair]:
        pins[index] = pin
    for index in ((7, 12), (0, 4), (11,))[pair]:
        pins[index] = output
    return f'X{label} ' + ' '.join(pins) + f' {name}\n'


def fixture(family, supply, card, name):
    text = f'D74 isolated {family}, {supply} V\n.temp 25\n.options method=gear maxord=2 reltol=1e-4 trtol=1\n{card}'
    text += f'Vp vp 0 {supply}\nVtransfer input 0 DC 0\nVcin cin 0 DC 0 AC 1\n'
    pairs = range(3) if family == '4007' else range(1)
    for pair in pairs:
        text += instance(family, name, f't{pair}', 'input', f't{pair}out', pair)
        text += instance(family, name, f'c{pair}', 'cin', f'c{pair}out', pair)
        # Every active pair has its own sensed supply for switching current.
        text += f'Vsw{pair} sw{pair}vp 0 {supply}\n'
        text += instance(family, name, f's{pair}', 'pulse', f's{pair}out', pair, f'sw{pair}vp')
        text += f'CL{pair} s{pair}out 0 50p\n'
    text += f'Vclock pulse 0 PULSE(0 {supply} 100n 25n 25n 475n 1u)\n'
    drop = {5: .4, 10: .5, 15: 1.5}[supply]
    for label, vin, vout in [('sink', supply, drop), ('source', 0, supply-drop)] + (
            [('mid', 0, 2.5)] if supply == 5 else []):
        text += f'Vin{label} {label}in 0 {vin}\nVout{label} {label}out 0 {vout}\n'
        text += instance(family, name, label, f'{label}in', f'{label}out')
    text += f'Vquiet qvp 0 {supply}\n'
    if family == '4007':
        text += f'Xquiet qa qvp 0 0 qb 0 0 qc 0 0 qvp qd qe qvp {name}\n'
    else:
        for i in range(6):
            text += instance(family, name, f'q{i}', '0', f'q{i}out', vp='qvp')
    if (family, supply) == ('4007', 15):
        bias = json.loads((REPO / 'docs/work/eg2-node-qualification-evidence/fixture.json').read_text())['bias_volts']
        text += f'Xstack stvp stvp stdecay_gate stdecay_source stshared sthold_logic 0 strelease_sink stshared stattack_gate stattack_terminal stenv stvp stvp {name}\n'
        for i, (node, voltage) in enumerate(bias.items()):
            mapped = node.replace('x_dut.', 'xstack.') if node.startswith('x_dut.') else 'st' + node
            source = 'Vport' if node == 'shared' else f'Vbias{i}'
            text += f'{source} {mapped} 0 DC {voltage:.17e} AC {int(node == "shared")}\n'
    text += f'.save all\n.control\nset filetype=binary\nset noaskquit\nop\nwrite op.raw all\nac lin 1 1MEG 1MEG\nwrite ac.raw all\ndc Vtransfer 0 {supply} .01\nwrite dc.raw all\ntran .25n 3.1u 0 .25n\nwrite tran.raw all\nrusage all\nquit\n.endc\n.end\n'
    return text


def measurements(family, supply, plots):
    op, ac, dc, tran = [plots[k] for k in ('op', 'ac', 'dc', 'tran')]
    require(vec(ac, 'frequency', 1) == [complex(1e6, 0)], 'wrong AC frequency')
    sweep = vec(dc, 'v(v-sweep)', supply*100+1)
    require(abs(sweep[0]) < 1e-12 and abs(sweep[-1]-supply) < 1e-10, 'incomplete DC sweep')
    times = vec(tran, 'time')
    require(len(times) >= 12401 and abs(times[0]) < 1e-15 and abs(times[-1]-3.1e-6) < 1e-15, 'short transient')
    gates = []
    diagnostics = {}
    pairs = 3 if family == '4007' else 1
    cin = -vec(ac, 'i(vcin)', 1)[0].imag/(2*math.pi*1e6*pairs)
    gates += [gate('input_capacitance_max', cin, 0, 7.5e-12), gate('input_capacitance_typical', cin, 4.95e-12, 5.05e-12)]
    for pair in range(pairs):
        output = vec(dc, f'v(t{pair}out)', len(sweep))
        vil, vih = {5: (1., 4.), 10: (2., 8.), 15: (2.5, 12.5)}[supply]
        for label, vin, low, high in [('rail_high', 0, supply-.05, supply), ('rail_low', supply, 0, .05),
                                      ('vil', vil, .9*supply, supply), ('vih', vih, 0, .1*supply),
                                      ('vil_typical', .45*supply, .9*supply, supply), ('vih_typical', .55*supply, 0, .1*supply)]:
            gates.append(gate(f'pair{pair}_{label}', output[round(vin*100)], low, high))
        current = vec(dc, 'i(vtransfer)', len(sweep))
        for endpoint in (0, -1):
            gates.append(gate(f'pair{pair}_input_leakage_{endpoint}', abs(current[endpoint])/pairs, 0, .1e-6))
        output = vec(tran, f'v(s{pair}out)', len(times))
        fall = [crossing(times, output, supply*f, False, 1.1e-6, 1.6e-6) for f in (.9, .5, .1)]
        rise = [crossing(times, output, supply*f, True, 1.6e-6, 2.1e-6) for f in (.1, .5, .9)]
        input_values = vec(tran, 'v(pulse)', len(times))
        input_rise = crossing(times, input_values, supply/2, True, 1.1e-6, 1.6e-6)
        input_fall = crossing(times, input_values, supply/2, False, 1.6e-6, 2.1e-6)
        actual = (rise[2]-rise[0], fall[2]-fall[0], rise[1]-input_fall, fall[1]-input_rise)
        targets = ({5: (90, 75, 60, 60), 10: (45, 40, 30, 30), 15: (35, 30, 25, 25)} if family == '4007'
                   else {5: (100, 100, 65, 65), 10: (50, 50, 40, 40), 15: (40, 40, 30, 30)})[supply]
        maxima = ({5: (180, 150, 125, 125), 10: (90, 80, 75, 75), 15: (70, 60, 55, 55)} if family == '4007'
                  else {5: (200, 200, 125, 125), 10: (100, 100, 75, 75), 15: (80, 80, 55, 55)})[supply]
        for label, value, target, maximum in zip(('rise', 'fall', 'plh', 'phl'), actual, targets, maxima):
            gates += [gate(f'pair{pair}_{label}_max', value, 0, maximum*1e-9),
                      gate(f'pair{pair}_{label}_typical', value, (target-.5)*1e-9, (target+.5)*1e-9)]
        diagnostics[f'pair{pair}_dynamic_current_a'] = -integral(times, vec(tran, f'i(vsw{pair})', len(times)), 1.1e-6, 2.1e-6)
    typical = ({5: 1., 10: 2.5, 15: 10.} if family == '4007' else {5: .88, 10: 2.25, 15: 8.8})[supply]*1e-3
    precision = ({5: .05, 10: .05, 15: .5} if family == '4007' else {5: .005, 10: .005, 15: .05})[supply]*1e-3
    for label, sign in [('sink', -1), ('source', 1)] + ([('mid', 1)] if supply == 5 else []):
        value = sign*scalar(op, f'i(vout{label})')
        target = ((5.0 if family == '4007' else 4.2)*1e-3) if label == 'mid' else typical
        tol = .05e-3 if label == 'mid' else precision
        minimum = 2.4e-3 if label == 'mid' else {5: .51e-3, 10: 1.3e-3, 15: 3.4e-3}[supply]
        gates += [gate(label+'_drive_min', value, minimum, 1.), gate(label+'_drive_typical', value, target-tol, target+tol)]
    quiet = -scalar(op, 'i(vquiet)')
    gates.append(gate('package_quiescent_max', quiet, 0, {5: .25e-6, 10: .5e-6, 15: 1e-6}[supply]))
    diagnostics['package_quiescent_a'] = quiet
    diagnostics['package_quiescent_typical_a'] = {5: .0005e-6, 10: .0010e-6, 15: .0015e-6}[supply]
    diagnostics['dynamic_formula_a'] = ({5: .7e-3, 10: 1.4e-3, 15: 2.2e-3} if family == '4007' else {5: .3e-3, 10: .6e-3, 15: .9e-3})[supply] + quiet/6
    if (family, supply) == ('4007', 15):
        bias = json.loads((REPO / 'docs/work/eg2-node-qualification-evidence/fixture.json').read_text())['bias_volts']
        for node, voltage in bias.items():
            mapped = node.replace('x_dut.', 'xstack.') if node.startswith('x_dut.') else 'st'+node
            require(abs(scalar(op, 'v('+mapped+')')-voltage) <= 1e-9, 'stack frozen bias mismatch')
        port = vec(ac, 'v(stshared)', 1)[0]
        require(abs(port-1) < 1e-12, 'wrong stack AC drive')
        y = -vec(ac, 'i(vport)', 1)[0]/port
        diagnostics['stack_conductance_s'] = y.real
        diagnostics['stack_signed_capacitance_f'] = y.imag/(2*math.pi*1e6)
    return dict(gates=gates, diagnostics=diagnostics, passed=all(g['passed'] for g in gates))


def reserve(ledger, phase):
    require(phase in ('baseline', 'candidate1', 'candidate2'), 'unbriefed phase')
    ledger.setdefault('phases', {})
    if phase not in ledger['phases']:
        require(not ledger.get('stopped'), 'native candidate work has stopped')
        require(phase == 'baseline' or 'baseline' in ledger['phases'], 'baseline must precede candidates')
        require(sum(p.startswith('candidate') for p in ledger['phases']) < 2 or phase == 'baseline', 'candidate allowance exhausted')
        ledger['phases'][phase] = {}
    ledger.setdefault('joined_runs', 0)
    require(ledger['joined_runs'] <= 1, 'joined allowance exceeded')


def reserve_joined(ledger, qualification):
    require(not ledger.get('stopped'), 'qualification failure stops joined work')
    require(qualification['passed'] and qualification['cases'] == 6 and len(qualification['results']) == 6,
            'source gates have not all passed')
    require({r['label'] for r in qualification['results']} == {f'{f}-{s}' for f, s in MATRIX}, 'incomplete joined prerequisites')
    for result in qualification['results']:
        require(result['passed'] and result['gates'], 'failed source case')
        for measured in result['gates']:
            require(gate(measured['label'], measured['value'], measured['low'], measured['high'])['passed'], 'failed source gate')
    require(ledger.get('joined_runs', 0) == 0, 'joined allowance consumed')
    ledger['joined_runs'] = 1


def record_verdict(ledger, phase, passed):
    require(type(passed) is bool, 'invalid qualification verdict')
    entries = ledger['phases'][phase]
    require(set(entries) == {f'{f}-{s}' for f, s in MATRIX}, 'incomplete matrix verdict')
    require(all(entry['status'] == 'complete' for entry in entries.values()), 'incomplete native case')
    ledger.setdefault('qualification', {})[phase] = passed
    if phase.startswith('candidate') and not passed:
        ledger['stopped'] = phase + ' failed source qualification; no additional candidate or joined run'


def validate_log(log):
    require(not re.search(r'error|warning|timestep too small|singular matrix|doanalyses:|\bnan\b', log, re.I), 'native log failure')
    require('Total analysis time' in log and 'Total iterations' in log, 'missing native resource counters')


def stock_tool():
    version = subprocess.run([str(REPO/'scripts/ngspice.sh'), '--version'], check=True, capture_output=True, text=True)
    require('ngspice-47' in version.stdout+version.stderr, 'requires stock ngspice 47')
    tool = Path(os.environ.get('NGSPICE', str(Path.home()/'.local/opt/ngspice-47/bin/ngspice'))).resolve()
    require(tool.is_file(), 'missing native tool')
    return tool, version


def same_native_inputs(first, second):
    # The historical harness hash is provenance. Identical executable decks,
    # models, sources, protocol, wrapper, binary and version reuse their results
    # when only offline audit tests have been added to the harness.
    return {k: v for k, v in first.items() if k != 'fixture_script_sha256'} == {
        k: v for k, v in second.items() if k != 'fixture_script_sha256'}


def audit_phase(phase, family=None):
    """Recheck complete native caches without authorizing another analysis."""
    report = json.loads((EVIDENCE/(phase+'.json')).read_text())
    require(report['phase'] == phase and report['cases'] == 6 and len(report['results']) == 6, 'incomplete matrix')
    require(report['identity']['source_sha256'] == source_hashes(), 'changed sources')
    tool = Path(os.environ.get('NGSPICE', str(Path.home()/'.local/opt/ngspice-47/bin/ngspice'))).resolve()
    require(digest(tool) == report['identity']['tool_sha256'], 'missing or changed native tool')
    require(digest(PROTOCOL) == report['identity']['protocol_sha256'], 'changed protocol')
    require(digest(REPO/'scripts/ngspice.sh') == report['identity']['wrapper_sha256'], 'changed native wrapper')
    ledger = json.loads((CACHE/'ledger.json').read_text())
    require(ledger['joined_runs'] == 0 and len(ledger['phases']) <= 3, 'unexpected allowance')
    require(set(r['label'] for r in report['results']) == {f'{f}-{s}' for f, s in MATRIX}, 'wrong matrix inventory')
    for result in report['results']:
        f, supply = result['label'].split('-')
        if family is not None and f != family:
            continue
        work = Path(result['cache'])
        record = json.loads((work/'record.json').read_text())
        require(record == result['record'] and record['returncode'] == 0, 'changed native record')
        entry = ledger['phases'][phase][result['label']]
        require(entry == {'key': work.name, 'status': 'complete'}, 'incomplete ledger entry')
        require(sha(json.dumps(record['inputs'], sort_keys=True).encode()) == work.name, 'wrong cache key')
        for name, expected in record['sha256'].items():
            require(digest(work/name) == expected, 'changed cached '+name)
        require(digest(work/'circuit.cir') == record['inputs']['deck_sha256'], 'wrong deck identity')
        deck = (work/'circuit.cir').read_text()
        start = deck.index('.model ')
        end = deck.index('\n.ends ', start)
        end = deck.index('\n', end+1)
        require(sha(deck[start:end+1].encode()) == record['inputs']['model_sha256'], 'wrong model identity')
        validate_log((work/'ngspice.log').read_text())
        measured = measurements(f, int(supply), {name: raw(work/(name+'.raw')) for name in ('op', 'ac', 'dc', 'tran')})
        require(all(measured[k] == result[k] for k in measured), 'changed source measurements or gates')
    require(report['passed'] == all(r['passed'] for r in report['results']), 'inconsistent qualification verdict')
    return report


def run(phase):
    require(os.nice(0) == 19 and os.environ.get('CARGO_BUILD_JOBS') == '4', 'run at nice 19 with CARGO_BUILD_JOBS=4')
    require(Path(os.environ.get('CARGO_TARGET_DIR', '')).expanduser() == Path.home()/'.cache/ms20-target-cmos-qualification', 'wrong dedicated target')
    files = ['scripts/qualify-cmos.py', 'docs/work/cmos-qualification-protocol.md', 'crates/ms20-lab/examples/cmos_qualification.rs',
             'crates/ms20-circuit/src/devices.rs', 'crates/ms20-lab/src/models.rs']
    subprocess.run(['git', 'diff', '--exit-code', 'HEAD', '--', *files], cwd=REPO, check=True, capture_output=True)
    for file in files:
        subprocess.run(['git', 'ls-files', '--error-unmatch', file], cwd=REPO, check=True, capture_output=True)
    sources = source_hashes()
    tool, version = stock_tool()
    exported = subprocess.run(['cargo', 'run', '--offline', '-q', '-p', 'ms20-lab', '--example', 'cmos_qualification', '--', phase],
                              cwd=REPO, check=True, capture_output=True, text=True)
    cards = json.loads(exported.stdout)
    require(cards['phase'] == phase and set(cards['cards']) == {'4007', '4069'}, 'wrong exported cards')
    CACHE.mkdir(exist_ok=True)
    EVIDENCE.mkdir(exist_ok=True)
    ledger_path = CACHE/'ledger.json'
    ledger = json.loads(ledger_path.read_text()) if ledger_path.exists() else {'phases': {}, 'joined_runs': 0}
    reserve(ledger, phase)
    save(ledger_path, ledger)
    identity = dict(machine=Path('/etc/hostname').read_text().strip(), tool_sha256=digest(tool), tool_version=version.stdout+version.stderr,
                    wrapper_sha256=digest(REPO/'scripts/ngspice.sh'), source_sha256=sources, protocol_sha256=digest(PROTOCOL),
                    fixture_script_sha256=digest(Path(__file__)), cards_sha256=sha(exported.stdout.encode()),
                    commit=subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=REPO, text=True).strip())
    require(identity['machine'] == 'lab-linux', 'this matrix is recorded on the Linux workstation')
    results = []
    for family, supply in MATRIX:
        label = f'{family}-{supply}'
        deck = fixture(family, supply, cards['cards'][family], cards['names'][family])
        inputs = {k: v for k, v in identity.items() if k != 'commit'}
        inputs.update(deck_sha256=sha(deck.encode()), model_sha256=sha(cards['cards'][family].encode()))
        key = sha(json.dumps(inputs, sort_keys=True).encode())
        work = CACHE/'native'/key
        entry = ledger['phases'][phase].get(label)
        if entry is not None:
            require(entry['status'] == 'complete', 'incomplete case; no retry: '+label)
            work = CACHE/'native'/entry['key']
            record = json.loads((work/'record.json').read_text())
            require(same_native_inputs(record['inputs'], inputs) and record['returncode'] == 0, 'changed cache identity')
            require(sha(json.dumps(record['inputs'], sort_keys=True).encode()) == work.name, 'wrong cache key')
            for name, expected in record['sha256'].items():
                require(digest(work/name) == expected, 'changed cached '+name)
        else:
            require(not work.exists(), 'orphan or incomplete cache; no retry')
            work.mkdir(parents=True)
            (work/'circuit.cir').write_text(deck)
            ledger['phases'][phase][label] = dict(key=key, status='reserved')
            save(ledger_path, ledger)
            before = resource.getrusage(resource.RUSAGE_CHILDREN)
            started = time.monotonic()
            command = [str(REPO/'scripts/ngspice.sh'), '-b', '-o', 'ngspice.log', 'circuit.cir']
            result = subprocess.run(command, cwd=work, capture_output=True, text=True)
            after = resource.getrusage(resource.RUSAGE_CHILDREN)
            (work/'console.log').write_text(result.stdout+result.stderr)
            record = dict(inputs=inputs, commit=identity['commit'], command=command, returncode=result.returncode,
                          wall_seconds=time.monotonic()-started,
                          child_cpu_seconds=after.ru_utime+after.ru_stime-before.ru_utime-before.ru_stime,
                          child_maxrss_kib=after.ru_maxrss,
                          sha256={p.name: digest(p) for p in work.iterdir() if p.is_file()})
            save(work/'record.json', record)
        require(record['returncode'] == 0, 'native case failed; stop')
        validate_log((work/'ngspice.log').read_text())
        plots = {name: raw(work/(name+'.raw')) for name in ('op', 'ac', 'dc', 'tran')}
        measured = measurements(family, supply, plots)
        ledger['phases'][phase][label]['status'] = 'complete'
        save(ledger_path, ledger)
        measured.update(label=label, cache=str(work), record=record)
        results.append(measured)
        print(label, 'PASS' if measured['passed'] else 'FAIL', ', '.join(g['label'] for g in measured['gates'] if not g['passed']), flush=True)
    report = dict(phase=phase, identity=identity, cases=len(results), passed=all(r['passed'] for r in results), results=results)
    record_verdict(ledger, phase, report['passed'])
    save(ledger_path, ledger)
    save(EVIDENCE/(phase+'.json'), report)
    save(EVIDENCE/'ledger.json', ledger)
    return report


class SourceGateTests(unittest.TestCase):
    def test_mc14007_source_targets_recheck_each_native_pair_and_frozen_stack(self):
        for phase in ('baseline', 'candidate1'):
            audit_phase(phase, '4007')

    def test_mc14069_source_targets_recheck_native_loading_drive_and_switching(self):
        for phase in ('baseline', 'candidate1'):
            audit_phase(phase, '4069')

    def test_source_gate_mutations_detect_changed_drive_loading_and_missing_native_output(self):
        report = json.loads((EVIDENCE/'candidate1.json').read_text())
        case = next(r for r in report['results'] if r['label'] == '4069-15')
        work = Path(case['cache'])
        plots = {name: raw(work/(name+'.raw')) for name in ('op', 'ac', 'dc', 'tran')}
        clean = measurements('4069', 15, plots)
        gates = {g['label']: g for g in clean['gates']}
        self.assertTrue(gates['sink_drive_typical']['passed'])
        self.assertTrue(gates['input_capacitance_max']['passed'])
        plots['op']['i(voutsink)'][0] *= .5
        plots['ac']['i(vcin)'][0] *= 2
        mutated = {g['label']: g for g in measurements('4069', 15, plots)['gates']}
        self.assertFalse(mutated['sink_drive_typical']['passed'])
        self.assertFalse(mutated['input_capacitance_max']['passed'])
        del plots['tran']['v(s0out)']
        with self.assertRaises(ValueError):
            measurements('4069', 15, plots)

    def test_source_bounds_reject_nan_and_do_not_accept_typical_or_maximum_misses(self):
        self.assertFalse(gate('Cin maximum', 10e-12, 0, 7.5e-12)['passed'])
        self.assertFalse(gate('drive typical', 6.8e-3, 9.5e-3, 10.5e-3)['passed'])
        self.assertFalse(gate('delay maximum', 126e-9, 0, 125e-9)['passed'])
        self.assertTrue(gate('Cin typical', 5e-12, 4.95e-12, 5.05e-12)['passed'])
        for value in (float('nan'), float('inf')):
            with self.assertRaises(ValueError):
                gate('invalid', value, 0, 1)

    def test_crossings_and_current_reject_short_nan_missing_or_incomplete_intervals(self):
        self.assertEqual(crossing([0., 1., 2.], [0., 2., 4.], 1., True, 0., 2.), .5)
        self.assertEqual(integral([0., 1., 2.], [0., 2., 4.], .5, 1.5), 2.)
        for times, values in [([0.], [0.]), ([0., 1.], [0.]), ([0., 1.], [0., float('nan')])]:
            with self.assertRaises(ValueError):
                crossing(times, values, 1., True, 0., 1.)
            with self.assertRaises(ValueError):
                integral(times, values, 0., 1.)
        with self.assertRaises(ValueError):
            crossing([0., 1.], [0., .1], 1., True, 0., 1.)
        with self.assertRaises(ValueError):
            integral([0., 1.], [0., 1.], 0., 2.)
        with self.assertRaises(ValueError):
            vec({}, 'missing')

    def test_raw_parser_rejects_nan_truncation_duplicate_and_empty_data(self):
        header = b'Flags: real\nNo. Variables: 1\nNo. Points: 1\nVariables:\n0 v(a) voltage\nBinary:\n'
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)/'test.raw'
            path.write_bytes(header+struct.pack('<d', 1.))
            self.assertEqual(raw(path), {'v(a)': [1.]})
            for data in (header, header+struct.pack('<d', float('nan')), header+struct.pack('<dd', 1., 2.),
                         header.replace(b'Points: 1', b'Points: 0'),
                         header.replace(b'Variables: 1', b'Variables: 2').replace(b'Binary:', b'1 v(a) voltage\nBinary:')+struct.pack('<dd', 1., 2.)):
                path.write_bytes(data)
                with self.assertRaises(ValueError):
                    raw(path)

    def test_matrix_has_real_pairs_stack_and_no_guessed_shared_charge(self):
        for family, supply in MATRIX:
            deck = fixture(family, supply, '* card\n', 'CARD')
            self.assertEqual(deck.count('\nop\n'), 1)
            self.assertEqual(deck.count('\ntran '), 1)
            self.assertIn('50p', deck)
            self.assertIn('25n 25n 475n 1u', deck)
            if family == '4007':
                self.assertIn('Xt0 t0u1 vp 0 0 t0u5 input 0 t0out 0 0 vp t0u12 t0out vp CARD', deck)
                self.assertIn('Xt1 t1out vp input 0 t1out 0 0 t1u8 0 0 vp t1u12 t1u13 vp CARD', deck)
                self.assertIn('Xt2 t2u1 vp 0 0 t2u5 0 0 t2u8 0 input vp t2out t2u13 vp CARD', deck)
            if (family, supply) == ('4007', 15):
                self.assertIn('Xstack stvp stvp stdecay_gate stdecay_source stshared sthold_logic 0 strelease_sink stshared', deck)
                self.assertNotIn('Cshared', deck)

    def test_ledger_enforces_two_candidates_and_one_joined_after_all_gates(self):
        ledger = {}
        with self.assertRaises(ValueError):
            reserve(ledger, 'candidate1')
        reserve(ledger, 'baseline')
        reserve(ledger, 'candidate1')
        reserve(ledger, 'candidate2')
        with self.assertRaises(ValueError):
            reserve(ledger, 'candidate3')
        for qualification in ({'passed': False, 'cases': 6}, {'passed': True, 'cases': 5}, {'passed': True, 'cases': 6, 'results': []}):
            with self.assertRaises(ValueError):
                reserve_joined(ledger, qualification)
        qualified = {'passed': True, 'cases': 6, 'results': [
            {'label': f'{f}-{s}', 'passed': True, 'gates': [gate('example', 1., 0., 2.)]} for f, s in MATRIX]}
        reserve_joined(ledger, qualified)
        with self.assertRaises(ValueError):
            reserve_joined(ledger, qualified)

    def test_complete_native_identity_reuses_only_identical_deck_model_source_and_tool(self):
        original = dict(deck='one', model='one', source='one', tool='one', fixture_script_sha256='old')
        changed_audit = dict(original, fixture_script_sha256='new')
        self.assertTrue(same_native_inputs(original, changed_audit))
        for field in ('deck', 'model', 'source', 'tool'):
            self.assertFalse(same_native_inputs(original, dict(changed_audit, **{field: 'changed'})))

    def test_failed_candidate_latches_native_stop_and_incomplete_matrix_never_passes(self):
        ledger = {'phases': {'baseline': {}, 'candidate1': {}}}
        with self.assertRaises(ValueError):
            record_verdict(ledger, 'candidate1', True)
        ledger['phases']['candidate1'] = {f'{f}-{s}': {'status': 'complete'} for f, s in MATRIX}
        ledger['phases']['candidate1']['4007-5']['status'] = 'reserved'
        with self.assertRaises(ValueError):
            record_verdict(ledger, 'candidate1', True)
        ledger['phases']['candidate1']['4007-5']['status'] = 'complete'
        record_verdict(ledger, 'candidate1', False)
        with self.assertRaises(ValueError):
            reserve(ledger, 'candidate2')
        with self.assertRaises(ValueError):
            reserve_joined(ledger, {'passed': True, 'cases': 6, 'results': []})

    def test_native_log_and_missing_tool_fail_closed(self):
        good = 'Total analysis time = 1\nTotal iterations = 5\n'
        validate_log(good)
        for bad in ('', good+'\nWarning: bad', good+'\nError: bad', good+'\nNaN'):
            with self.assertRaises(ValueError):
                validate_log(bad)
        with mock.patch('subprocess.run', side_effect=FileNotFoundError('missing tool')):
            with self.assertRaises(FileNotFoundError):
                stock_tool()
        with mock.patch('subprocess.run', return_value=subprocess.CompletedProcess([], 0, stdout='ngspice-46', stderr='')):
            with self.assertRaises(ValueError):
                stock_tool()


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('action', choices=('test', 'baseline', 'candidate1', 'candidate2'))
    args = parser.parse_args()
    if args.action == 'test':
        unittest.main(argv=[__file__])
    else:
        # Qualification misses are recorded results, not crashes or permission to retry.
        run(args.action)
