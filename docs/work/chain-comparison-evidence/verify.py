"""Run the brief's debug checks in the worker's persistent, low-priority service."""
import hashlib
import json
import os
from pathlib import Path
import re
import resource
import socket
import subprocess
import time

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parents[2]
ENVIRONMENT = json.loads((ROOT / 'checks-interrupted.json').read_text())['environment']
EXCLUSIONS = [
    'every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start',
    'retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs',
    'cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool',
]
COMMANDS = [
    ('fmt', ['cargo', 'fmt', '--all', '--', '--check']),
    ('clippy', ['cargo', 'clippy', '--offline', '--workspace', '--all-targets', '--', '-D', 'warnings']),
    ('workspace', ['cargo', 'test', '--offline', '--workspace', '--no-fail-fast', '--', '--test-threads=1',
                   *[word for name in EXCLUSIONS for word in ['--skip', name]]]),
    ('examples', ['cargo', 'test', '--offline', '--workspace', '--examples', '--', '--test-threads=1']),
    ('python', ['python', '-m', 'unittest', 'discover', '-s', str(ROOT), '-p', 'test_*.py', '-v']),
    ('raw-gate', ['python', 'docs/work/filters-l3-evidence/run.py', 'test']),
    ('runner', ['python', '-m', 'unittest', 'discover', '-s', 'docs/work/chain-note-evidence', '-p', 'test_*.py', '-v']),
]


def main():
    if socket.gethostname() != 'lab-linux' or os.nice(0) != 19:
        raise RuntimeError('verification requires the Linux workstation at nice 19')
    report = {'machine': socket.gethostname(), 'source_commit': subprocess.check_output(
        ['git', 'rev-parse', 'HEAD'], cwd=REPO, text=True).strip(), 'nice': os.nice(0),
        'io_priority': 'systemd IOSchedulingClass=idle', 'profile': 'debug',
        'environment': ENVIRONMENT, 'commands': {}, 'status': 'running',
        'exclusions': EXCLUSIONS, 'interrupted_attempt': 'checks-interrupted.json'}
    def save():
        (ROOT / 'checks.json').write_text(json.dumps(report, indent=2, allow_nan=False) + '\n')
    save()
    environment = {**os.environ, **ENVIRONMENT}
    for name, command in COMMANDS:
        print('Starting ' + name, flush=True)
        before, start = resource.getrusage(resource.RUSAGE_CHILDREN), time.monotonic()
        path = ROOT / (name + '-checks.log')
        with path.open('w') as log:
            result = subprocess.run(command, cwd=REPO, env=environment, stdout=log, stderr=subprocess.STDOUT, check=False)
        after = resource.getrusage(resource.RUSAGE_CHILDREN)
        data = path.read_bytes()
        entry = {'argv': command, 'exit_code': result.returncode, 'wall_seconds': time.monotonic() - start,
                 'child_cpu_seconds': after.ru_utime + after.ru_stime - before.ru_utime - before.ru_stime,
                 'log': str(path), 'log_sha256': hashlib.sha256(data).hexdigest()}
        if name in ['workspace', 'examples']:
            counts = re.findall(r'test result: ok\. (\d+) passed; 0 failed; (\d+) ignored; 0 measured; (\d+) filtered out', data.decode())
            entry['counts'] = {key: sum(int(row[i]) for row in counts)
                               for i, key in enumerate(['passed', 'ignored', 'filtered_out'])}
        report['commands'][name] = entry
        if result.returncode:
            report['status'] = 'failed'
            save()
            raise SystemExit(result.returncode)
        save()
        print(name + ' passed', flush=True)
    report['status'] = 'passed'
    save()


if __name__ == '__main__':
    main()
