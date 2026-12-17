"""Fixed research build and exclusive two-run ledger. No retries or installation."""
import datetime
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import resource
import shutil
import struct
import subprocess
import sys
import time
import unittest
from unittest import mock

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
CACHE = Path.home() / '.cache/ms20-solver-observation'
SOURCE = Path.home() / '.cache/ms20-sources/ngspice-source/ngspice-47'
ARCHIVE = SOURCE.parent / 'ngspice-47.tar.gz'
ARCHIVE_HASH = '894e649651f1838a14095e5a5439e7d3aa63e87ede14d283173fda4fcdef675f'
ORIGINAL = Path.home() / '.cache/ms20-chain-joined/native/joined-L3'
DECK_HASH = 'cce198e735f4b42dc91ea654972b7c3e5979f3484a512aeb9677403239f6626a'
COUNTERS = ('Total iterations', 'Transient iterations', 'Circuit Equations',
            'Circuit original non-zeroes', 'Circuit fill-in non-zeroes',
            'Transient timepoints', 'Accepted timepoints', 'Rejected timepoints',
            'Transient iterations for the last time point')

spec = importlib.util.spec_from_file_location('prior_startup_audit',
    REPO / 'docs/work/joined-startup-evidence/audit.py')
prior = importlib.util.module_from_spec(spec)
spec.loader.exec_module(prior)
require, digest, save, read = prior.require, prior.digest, prior.save, prior.read


def environment():
    env = os.environ.copy()
    for name in ('NGSPICE', 'SPICE_SCRIPTS', 'SPICE_LIB_DIR', 'LD_LIBRARY_PATH',
                 'CFLAGS', 'CXXFLAGS', 'CPPFLAGS', 'LDFLAGS', 'LIBS'):
        env.pop(name, None)
    env['CARGO_BUILD_JOBS'] = '4'
    return env


def capture(command, **kwargs):
    return subprocess.check_output(command, text=True, **kwargs).strip()


def source_hashes(root):
    return {str(p.relative_to(root)): digest(p) for p in sorted(root.rglob('*'))
            if p.is_file()}


def timed(command, cwd, env, log):
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    start = time.monotonic()
    with log.open('w') as output:
        process = subprocess.run(command, cwd=cwd, env=env,
                                 stdout=output, stderr=subprocess.STDOUT)
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    return {'argv': list(map(str, command)), 'cwd': str(cwd),
            'exit_code': process.returncode, 'wall_seconds': time.monotonic() - start,
            'child_user_cpu_seconds': after.ru_utime - before.ru_utime,
            'child_system_cpu_seconds': after.ru_stime - before.ru_stime,
            'log': str(log), 'log_sha256': digest(log)}


def committed(path):
    content = subprocess.check_output(['git', 'show', 'HEAD:' + str(path.relative_to(REPO))],
                                      cwd=REPO)
    require(content == path.read_bytes(), 'uncommitted protocol or runner')


def prerequisites():
    for name in ('gcc', 'g++', 'make', 'flex', 'bison', 'libtool', 'python3', 'flock', 'ionice'):
        require(shutil.which(name) is not None, 'missing prerequisite ' + name)
    require(digest(ARCHIVE) == ARCHIVE_HASH, 'approved archive mismatch')
    require(digest(ORIGINAL / 'circuit.cir') == DECK_HASH, 'retained deck mismatch')
    for filename, key in [('circuit.cir', 'executable_deck_sha256'),
                          ('plot0.raw', 'raw_sha256'), ('ngspice.log', 'log_sha256')]:
        record = read(REPO / 'docs/work/chain-joined-evidence/joined-L3.json')
        require(digest(ORIGINAL / filename) == record[key], 'retained artifact mismatch')


def build(label):
    require(label in ('baseline', 'logging'), 'unknown build')
    require(os.getpriority(os.PRIO_PROCESS, 0) == 19, 'build at nice 19')
    prerequisites()
    if label == 'logging':
        require(read(HERE / 'baseline-identity.json')['exact_match'], 'baseline did not match')
        committed(HERE / 'logging.patch')
        committed(HERE / 'logging-protocol.md')
    root = CACHE / label
    root.mkdir(parents=True, exist_ok=False)
    provenance = {'machine': 'lab-linux', 'parent_commit': '2c795b40fe9725cf367df1b4ff6cd58caa4f65bf',
        'source_commit': capture(['git', 'rev-parse', 'HEAD'], cwd=REPO),
        'archive': str(ARCHIVE), 'archive_sha256': digest(ARCHIVE),
        'source': str(SOURCE), 'original_source_files': source_hashes(SOURCE),
        'compiler': capture(['gcc', '--version']), 'cxx_compiler': capture(['g++', '--version']),
        'make': capture(['make', '--version']), 'nice': os.getpriority(os.PRIO_PROCESS, 0),
        'build_jobs': 4, 'CFLAGS': '-m64 -O2', 'LDFLAGS': '-m64'}
    save(HERE / (label + '-build.json'), provenance)
    shutil.copytree(SOURCE, root / 'source')
    require(source_hashes(root / 'source') == provenance['original_source_files'], 'source copy mismatch')
    for path in [root / 'source', *(root / 'source').rglob('*')]:
        path.chmod(path.stat().st_mode | 0o200)
    if label == 'logging':
        subprocess.run(['patch', '-p1', '--batch', '-i', str(HERE / 'logging.patch')],
                       cwd=root / 'source', check=True)
        import make_patch
        original, observed = make_patch.scope()
        expected_hashes = dict(provenance['original_source_files'])
        for name, text in observed.items():
            require((root / 'source' / name).read_text() == text, 'applied observation mismatch ' + name)
            expected_hashes[name] = hashlib.sha256(text.encode()).hexdigest()
        require(source_hashes(root / 'source') == expected_hashes, 'unexpected research source change')
        provenance['observation_scope'] = {'original_bytes_restore_exactly': True,
            'changed_files': {name: {'original': hashlib.sha256(original[name].encode()).hexdigest(),
                'observed': expected_hashes[name]} for name in observed},
            'patch_sha256': digest(HERE / 'logging.patch')}
    work = root / 'build'
    work.mkdir()
    env = environment()
    env.update(CC='gcc', CXX='g++', CFLAGS='-m64 -O2', LDFLAGS='-m64')
    config = [str(root / 'source/configure'), '--with-x', '--enable-cider',
              '--prefix=' + str(root / 'never-installed')]
    provenance['configure'] = timed(config, work, env, root / 'configure.log')
    save(HERE / (label + '-build.json'), provenance)
    require(provenance['configure']['exit_code'] == 0, 'configure failed; stop, no retry')
    provenance['make_build'] = timed(['make', '-j4'], work, env, root / 'make.log')
    save(HERE / (label + '-build.json'), provenance)
    require(provenance['make_build']['exit_code'] == 0, 'build failed; stop, no retry')
    runtime = root / 'runtime'
    runtime.mkdir()
    init = (work / 'src/spinit').read_text()
    models = sorted(work.rglob('*.cm'))
    require(bool(models), 'missing built research code models')
    for model in models:
        init = init.replace(str(root / 'never-installed/lib/ngspice' / model.name), str(model))
    require('codemodel ' + str(root / 'never-installed') not in init, 'unresolved code-model path')
    (runtime / 'spinit').write_text(init)
    provenance['artifacts'] = {str(p): digest(p) for p in [work / 'src/ngspice',
        work / 'src/include/ngspice/config.h', work / 'config.log', work / 'config.status',
        runtime / 'spinit', *models]}
    provenance['approved_source_unchanged'] = source_hashes(SOURCE) == provenance['original_source_files']
    require(provenance['approved_source_unchanged'], 'approved source changed')
    save(HERE / (label + '-build.json'), provenance)


def counters(log):
    result = {}
    for key in COUNTERS:
        match = re.search(r'^' + re.escape(key) + r'\s*=\s*(\d+)\s*$', log, re.M)
        require(match is not None, 'missing counter ' + key)
        result[key] = int(match[1])
    failure = re.search(r'^doAnalyses: TRAN:  Timestep too small; time = .+$', log, re.M)
    require(failure is not None, 'missing retained failure')
    result['failure'] = failure[0]
    result['initialization'] = prior.operating_path(log)
    require('Using SPARSE 1.3 as Direct Linear Solver' in log, 'solver identity mismatch')
    return result


def identity(directory):
    require(digest(directory / 'circuit.cir') == DECK_HASH, 'electrical deck mismatch')
    original, names, rows = prior.raw(ORIGINAL / 'plot0.raw', keep_all=True)
    observed, new_names, new_rows = prior.raw(directory / 'plot0.raw', keep_all=True)
    require(names == new_names and len(rows) == len(new_rows) == 680, 'native inventory/length mismatch')
    pack = struct.Struct('<' + str(len(names)) + 'd').pack
    mismatch = next((i for i, (a, b) in enumerate(zip(rows, new_rows)) if pack(*a) != pack(*b)), None)
    a = counters((ORIGINAL / 'ngspice.log').read_text())
    b = counters((directory / 'ngspice.log').read_text())
    result = {'exact_match': mismatch is None and a == b, 'first_mismatching_row': mismatch,
        'stock_counters': a, 'research_counters': b, 'points': observed['points'],
        'voltage_vectors': len(names) - 1, 'stock_final_seconds': original['reached_seconds'],
        'research_final_seconds': observed['reached_seconds'],
        'all_values_finite': True, 'complete_0_3_seconds': observed['reached_seconds'] >= 0.3}
    return result


def once(label):
    require(label in ('baseline', 'logging'), 'unknown run')
    require(os.getpriority(os.PRIO_PROCESS, 0) == 19, 'run at nice 19')
    committed(HERE / 'protocol.md')
    committed(Path(__file__).resolve())
    if label == 'logging':
        require(read(HERE / 'baseline-identity.json')['exact_match'], 'baseline mismatch')
        committed(HERE / 'logging.patch')
        committed(HERE / 'logging-protocol.md')
    build_record = read(HERE / (label + '-build.json'))
    for path, expected in build_record['artifacts'].items():
        require(digest(path) == expected, 'build artifact changed')
    require(digest(ORIGINAL / 'circuit.cir') == DECK_HASH, 'retained deck changed')
    root = CACHE / label
    work = root / 'one-run'
    work.mkdir()  # Exclusive: even an interrupted attempt cannot be retried.
    save(work / 'allowance.json', {'consumed': True, 'label': label,
        'source_commit': capture(['git', 'rev-parse', 'HEAD'], cwd=REPO),
        'start_utc': datetime.datetime.now(datetime.timezone.utc).isoformat()})
    shutil.copyfile(ORIGINAL / 'circuit.cir', work / 'circuit.cir')
    env = environment()
    env.update(NGSPICE=str(root / 'build/src/ngspice'), SPICE_SCRIPTS=str(root / 'runtime'))
    version = capture([str(REPO / 'scripts/ngspice.sh'), '--version'], env=env)
    require('ngspice-47' in version and 'Compiled with KLU' in version, 'wrong research tool')
    command = [str(REPO / 'scripts/ngspice.sh'), '-b', '-o', 'ngspice.log', 'circuit.cir']
    run = timed(command, work, env, work / 'console.log')
    run.update(machine='lab-linux', tool=version, environment={k: env[k] for k in ('NGSPICE', 'SPICE_SCRIPTS')},
        sha256={p.name: digest(p) for p in work.iterdir() if p.is_file()},
        build_record_sha256=digest(HERE / (label + '-build.json')))
    save(HERE / (label + '-run.json'), run)
    result = identity(work)
    save(HERE / (label + '-identity.json'), result)
    require(result['exact_match'], 'native identity mismatch; stop, no logging run or retry')


class Tests(unittest.TestCase):
    def test_prerequisite_gate_rejects_missing_tool(self):
        with mock.patch.object(shutil, 'which', return_value=None), self.assertRaisesRegex(ValueError, 'missing prerequisite'):
            prerequisites()

    def test_stock_parser_rejects_nan_short_and_missing_data(self):
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / 'plot.raw'
            with self.assertRaises(FileNotFoundError):
                prior.raw(p)
            data = (ORIGINAL / 'plot0.raw').read_bytes()
            p.write_bytes(data[:-8])
            with self.assertRaises(ValueError):
                prior.raw(p)
            offset = data.index(b'Binary:\n') + len(b'Binary:\n')
            p.write_bytes(data[:offset] + struct.pack('<d', float('nan')) + data[offset + 8:])
            with self.assertRaisesRegex(ValueError, 'nonfinite'):
                prior.raw(p)

    def test_retained_failure_counters_are_required(self):
        with self.assertRaises(ValueError):
            counters('')
        self.assertEqual(counters((ORIGINAL / 'ngspice.log').read_text())['Accepted timepoints'], 680)

    def test_stock_identity_is_exact_but_incomplete(self):
        result = identity(ORIGINAL)
        self.assertTrue(result['exact_match'])
        self.assertFalse(result['complete_0_3_seconds'])

    def test_allowance_cannot_be_reserved_twice(self):
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'one-run'
            path.mkdir()
            with self.assertRaises(FileExistsError):
                path.mkdir()

    def test_identity_gate_rejects_mismatched_vector_deck_and_counter(self):
        import tempfile
        with tempfile.TemporaryDirectory() as tmp:
            work = Path(tmp)
            for name in ('circuit.cir', 'plot0.raw', 'ngspice.log'):
                shutil.copyfile(ORIGINAL / name, work / name)
            data = (work / 'plot0.raw').read_bytes()
            offset = data.index(b'Binary:\n') + len(b'Binary:\n') + 8
            value = struct.unpack('<d', data[offset:offset + 8])[0]
            (work / 'plot0.raw').write_bytes(data[:offset] + struct.pack('<d', value + 1) + data[offset + 8:])
            self.assertFalse(identity(work)['exact_match'])
            shutil.copyfile(ORIGINAL / 'plot0.raw', work / 'plot0.raw')
            (work / 'ngspice.log').write_text((ORIGINAL / 'ngspice.log').read_text().replace(
                'Accepted timepoints = 680', 'Accepted timepoints = 679'))
            self.assertFalse(identity(work)['exact_match'])
            (work / 'circuit.cir').write_text('changed deck')
            with self.assertRaisesRegex(ValueError, 'deck mismatch'):
                identity(work)

    def test_research_features_match_except_date_and_local_paths(self):
        headers = []
        for label in ('baseline', 'logging'):
            text = (CACHE / label / 'build/src/include/ngspice/config.h').read_text()
            headers.append([line for line in text.splitlines() if not line.startswith((
                '#define NGSPICEBINDIR ', '#define NGSPICEBUILDDATE ',
                '#define NGSPICEDATADIR ', '#define NGSPICELIBDIR '))])
        self.assertEqual(headers[0], headers[1])
        baseline = read(HERE / 'baseline-build.json')
        logging = read(HERE / 'logging-build.json')
        for key in ('compiler', 'cxx_compiler', 'CFLAGS', 'LDFLAGS', 'build_jobs'):
            self.assertEqual(baseline[key], logging[key])


if __name__ == '__main__':
    if sys.argv[1:] == ['test']:
        unittest.main(argv=[sys.argv[0]], verbosity=2)
    else:
        action, label = sys.argv[1:]
        {'build': build, 'run': once}[action](label)
