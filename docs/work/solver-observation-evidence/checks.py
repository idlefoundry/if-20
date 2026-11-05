"""Run the exact stock debug checks; never select a research simulator."""
import os
from pathlib import Path
import sys

import research


def main():
    research.require(os.getpriority(os.PRIO_PROCESS, 0) == 19, 'checks at nice 19')
    env = research.environment()
    env.update(CARGO_TARGET_DIR=str(Path.home() / '.cache/ms20-target-solver-observation'),
               REQUIRE_NGSPICE='1', MS20_CHAIN_SHARE_SLOTS='1', PYTHONDONTWRITEBYTECODE='1')
    exclusions = [
        'every_manual_patch_joins_and_converges_for_25_ms_with_the_d28_start',
        'retained_manual_gate_records_match_every_current_deck_and_complete_all_14_runs',
        'cached_patch_gate_rechecks_deck_log_native_vectors_measurements_and_tool']
    commands = {
        'fmt': ['cargo', 'fmt', '--all', '--', '--check'],
        'clippy': ['cargo', 'clippy', '--offline', '--workspace', '--all-targets', '--', '-D', 'warnings'],
        'workspace-tests': ['cargo', 'test', '--offline', '--workspace', '--no-fail-fast', '--',
                            *[part for name in exclusions for part in ('--skip', name)]],
        'script-tests': [sys.executable, str(research.HERE / 'research.py'), 'test']}
    record = {'machine': 'omarchy', 'profile': 'debug', 'nice': 19,
        'source_commit': research.capture(['git', 'rev-parse', 'HEAD'], cwd=research.REPO),
        'environment': {k: env[k] for k in ('CARGO_TARGET_DIR', 'CARGO_BUILD_JOBS',
            'REQUIRE_NGSPICE', 'MS20_CHAIN_SHARE_SLOTS', 'PYTHONDONTWRITEBYTECODE')},
        'NGSPICE': 'unset; stock simulator', 'exclusions': exclusions, 'commands': {}}
    for name, command in commands.items():
        result = research.timed(command, research.REPO, env, research.HERE / (name + '.log'))
        record['commands'][name] = result
        research.save(research.HERE / 'checks.json', record)
        print(name, result['exit_code'], flush=True)
        research.require(result['exit_code'] == 0, name + ' failed')
    record['status'] = 'passed'
    research.save(research.HERE / 'checks.json', record)


if __name__ == '__main__':
    main()
