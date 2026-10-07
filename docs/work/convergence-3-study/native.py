#!/usr/bin/env python3
"""Transport exact decks and run every rung through the pinned native Windows kit."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import json
import os
import subprocess

ROOT = Path(__file__).resolve().parents[3]
TEMPLATES = Path(__file__).resolve().parent
RECORDS = Path(os.environ.get('CONVERGENCE_3_RECORDS', TEMPLATES)).resolve()
BASE = os.environ.get('CONVERGENCE_3_WINDOWS', r'C:\Users\idlewile\ms20-runs\convergence-3-20261007')
SSH = ['ssh', '-o', 'BatchMode=yes', 'windows']
RUNNER = ROOT / 'target/convergence-3/runner'
LABELS = ['L0', 'L1', 'L3', 'L3h', 'L3q', 'L3e', 'L5']
CASES = ['plain', 'single-vco', 'bright', 'self-oscillating']


def call(args):
    result = subprocess.run(args, cwd=ROOT, capture_output=True, text=True)
    if result.returncode:
        raise RuntimeError(f'{args}\n{result.stdout}\n{result.stderr}')
    return result.stdout


def transport(label, case):
    local = RECORDS / f'{label}-{case}'
    remote = BASE + '\\' + local.name
    call(SSH + [f"if (Test-Path '{remote}') {{ throw 'run exists' }}; New-Item -ItemType Directory -Path '{remote}' | Out-Null"])
    (local / 'accounted.cmd').write_text('@echo off\npowershell -NoProfile -ExecutionPolicy Bypass -File windows.ps1 -Run "%CD%"\n')
    destination = 'windows:' + remote.replace('\\', '/') + '/'
    call(['scp', str(local / 'input.cir'), str(local / 'accounted.cmd'), str(TEMPLATES / 'windows.ps1'), destination])
    return local, remote, destination


def run(label, case):
    local, remote, destination = transport(label, case)
    step = json.loads((local / 'settings.json').read_text())['solver']['maximum_step_seconds']
    print(f'Start {local.name} on Windows, step {step}', flush=True)
    call(SSH + [f"$env:NGSPICE_SLOTS_DIR=Join-Path $env:USERPROFILE '.cache\\ngspice-slots'; & '{BASE}\\native-runner.exe' '{remote}' '{step:.12e}'; if ($LASTEXITCODE -ne 0) {{ throw 'native runner failed' }}"])
    call(['scp', destination + '*', str(local)])
    print(call([str(RUNNER), 'collect', label, case]).strip(), flush=True)


if __name__ == '__main__':
    # Four independent cases; the native kit shares four slots with every other lab.
    for rung in LABELS:
        with ThreadPoolExecutor(max_workers=4) as pool:
            list(pool.map(lambda case: run(rung, case), CASES))
    print(call([str(RUNNER), 'study']), flush=True)
