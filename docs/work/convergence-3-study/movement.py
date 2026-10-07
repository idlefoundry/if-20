#!/usr/bin/env python3
"""Run only the four paired measurement decks; the after counterparts reuse L3."""
from concurrent.futures import ThreadPoolExecutor
from native import BASE, SSH, call, transport


def run(case):
    local, remote, destination = transport('movement', case)
    print(f'Start {local.name} on Windows', flush=True)
    call(SSH + [f"$env:NGSPICE_SLOTS_DIR=Join-Path $env:USERPROFILE '.cache\\ngspice-slots'; & '{BASE}\\native-runner.exe' '{remote}' '2e-6'; if ($LASTEXITCODE -ne 0) {{ throw 'native runner failed' }}"])
    call(['scp', destination + '*', str(local)])
    print(f'Collected {local.name}', flush=True)


with ThreadPoolExecutor(max_workers=4) as pool:
    list(pool.map(run, ['plain-before', 'lp-before', 'hp-before', 'hp-after']))
