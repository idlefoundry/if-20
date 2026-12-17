#!/usr/bin/env python3
"""Compile the task helpers against this worktree's debug libraries, offline."""
from pathlib import Path
import os
import subprocess
ROOT = Path(__file__).resolve().parents[3]
if os.getpriority(os.PRIO_PROCESS, 0) != 19:
    raise SystemExit('Run at nice 19 under ionice -c3, as the shared-machine rules requires.')
env = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / 'target/convergence-3'), CARGO_BUILD_JOBS='4')
subprocess.run(['cargo', 'build', '--offline', '-p', 'ms20-lab', '--lib'], cwd=ROOT, env=env, check=True)
deps = ROOT / 'target/convergence-3/debug/deps'
for helper in ['runner', 'movement', 'patch-records']:
    args = ['rustc', '--edition=2024', str(Path(__file__).with_name(helper + '.rs')), '-L', f'dependency={deps}', '-D', 'warnings']
    for name in ['ms20_lab', 'plugin_kit_spice', 'serde_json']:
        lib = max(deps.glob(f'lib{name}-*.rlib'), key=lambda p:p.stat().st_mtime)
        args += ['--extern', f'{name}={lib}']
    subprocess.run(args + ['-o', str(ROOT / 'target/convergence-3' / helper)], cwd=ROOT, check=True)
