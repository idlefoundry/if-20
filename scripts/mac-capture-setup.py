#!/usr/bin/env python3
"""Prepare only the dedicated K-2 capture project through the recording DAW's command-line interface."""
import json
import os
from fractions import Fraction
from pathlib import Path
import subprocess

ROOT = Path.home() / 'Code/MS20 Reference 2026-11-06'
BIN = os.environ.get('K2_DAW_CLI', 'daw')   # the recording DAW's command-line interface
DEVICE = 'com_motu_driver_proaudio_device:0001f2fffe015df2'


def cli(*args):
    p = subprocess.run([BIN, '--json', '-C', str(ROOT), *args], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr or p.stdout)
    return json.loads(p.stdout)


def ensure(kind, name, *args):
    for obj in cli('list', kind):
        if obj['name'] == name:
            return obj['id']
    return cli('add', kind, '--name', name, *args)['created'][0]


def main():
    meta = dict(root=str(ROOT), device=DEVICE, rig='rig_1a1b2f7e5670000', inputs=[], tracks=[])
    if cli('rigs','current')['rig']['id'] != meta['rig']:
        raise RuntimeError('Dedicated capture rig is not selected; no rig edits made.')
    master = next(x['id'] for x in cli('list', 'track') if x['subkind'] == 'master')
    cli('set', master + '/strip/mute', 'true')
    cli('rigs', 'role', 'speakers', 'ep_30')
    cli('rigs', 'active-speakers', 'ep_30')
    for name, ch in [('K2 Main Audio', 3)] + [(f'ADAT A {i}', 10+i) for i in range(1, 9)] + [(f'ADAT B {i}', 18+i) for i in range(1, 7)]:
        port = ensure('port', name, '--kind', 'audio-in', '--channels', '1', '--device', DEVICE, '--channel', str(ch))
        cli('ports', 'map', port, '--endpoint', f'ep_{ch+1}')
        track = ensure('track', name, '--input', json.dumps(dict(port=port, channels=[1], monitor='off', direct=False)))
        cli('set', track + '/strip/mute', 'true')
        meta['inputs'].append(dict(name=name, channel=ch, port=port, track=track))
        meta['tracks'].append(track)
    mp = ensure('port', 'K2 MIDI via 828ES', '--kind', 'midi-out', '--channels', '1', '--device', 'coremidi:out:-323940793')
    cli('ports', 'map', mp, 'coremidi:out:-323940793')
    diagnostic=[(str(Fraction(t)*2),str(Fraction(d)*2),60) for t,d in [('3','5'),('8.02','2'),('10.22','2'),('14.22','3'),('20','0.1'),('20.12','0.1'),('23','2')]]
    for name, length, notes in [('OSC', 60, [(6+12*i, 6, k) for i,k in enumerate([36,48,60,72])]), ('FILTER',60,[(6,44,60)]), ('ENV',80,[(6,10,60),(30,4,60),(44,16,60)]), ('EG2',120,diagnostic)]:
        mt = ensure('track', f'K2 {name} note sequence')
        ensure('device', f'K2 {name} MIDI only', '--kind', 'external-instrument', '--track', mt, '--hw', json.dumps(dict(midi_out=mp, midi_channel=1)))
        before = {x['name'] for x in cli('list','clip')}
        clip_name = f'{name} notes'
        clip = ensure('clip', clip_name, '--track', mt, '--position', '0', '--length', str(length), '--mute', 'true')
        if clip_name not in before:
            for pos,dur,key in notes:
                cli('add','note','--clip',clip,'--position',str(pos),'--duration',str(dur),'--key',str(key),'--velocity','0.8')
        cli('set',clip+'/mute','true')
        meta[name] = dict(clip=clip, beats=length, midi_track=mt)
    (ROOT/'capture-setup.json').write_text(json.dumps(meta,indent=2)+'\n')
    print(json.dumps(dict(tracks=len(meta['tracks']), clips={k:meta[k] for k in ['OSC','FILTER','ENV','EG2']})))


if __name__ == '__main__':
    main()
