#!/usr/bin/env python3
"""Desktop-operated recording menu. No audio/CV outputs; notes use MOTU DIN MIDI."""
import datetime
import json
import os
import math
import struct
import shutil
import tomllib
from pathlib import Path
import subprocess

ROOT = Path.home() / 'Code/MS20 Reference 2026-11-06'
BIN = os.environ.get('K2_DAW_CLI', 'daw')   # the recording DAW's command-line interface
META = json.loads((ROOT/'capture-setup.json').read_text())


def cli(*args):
    p = subprocess.run([BIN,'--json','-C',str(ROOT),*args],capture_output=True,text=True)
    if p.returncode:
        raise RuntimeError(p.stderr or p.stdout)
    return json.loads(p.stdout)


def inspect_wav(path, expected_frames):
    data=path.read_bytes()
    if len(data)<12 or data[:4]!=b'RIFF' or data[8:12]!=b'WAVE':
        raise ValueError('Invalid WAV header')
    chunks={}; offset=12
    while offset+8<=len(data):
        kind,size=struct.unpack_from('<4sI',data,offset);offset+=8
        if offset+size>len(data):raise ValueError('Truncated WAV')
        chunks[kind]=data[offset:offset+size];offset+=size+(size%2)
    fmt=chunks[b'fmt '];tag,ch,rate,_,align,bits=struct.unpack_from('<HHIIHH',fmt)
    if tag==65534 and len(fmt)>=40:tag=struct.unpack_from('<H',fmt,24)[0]
    body=chunks[b'data']
    if (tag,ch,rate,bits,align)!=(3,1,48000,32,4) or len(body)!=expected_frames*4:
        raise ValueError('Unexpected format or short recording')
    vals=struct.unpack('<'+str(expected_frames)+'f',body)
    if not all(math.isfinite(x) for x in vals):raise ValueError('Nonfinite recording')
    peak=max(map(abs,vals),default=0)
    return dict(frames=expected_frames,peak=peak,digital_silence=peak==0,clipped=peak>=1)


def levels():
    d=cli('levels',META['device'],'--seconds','2','--sample-rate','48000')
    (ROOT/'desktop-levels.json').write_text(json.dumps(d,indent=2)+'\n')
    print('Device:',d['stream']['device'],'rate:',d['stream']['sample_rate'])
    chans=d['inputs']
    for c in chans:
        if c['channel']==3 or 11<=c['channel']<=26:
            print(f"{c['channel']:2}: {c['name']:16} peak {c['peak_db']:7.1f} dBFS")
    if all(c['peak_db']<=-199 for c in chans):
        print('ALL INPUTS ARE DIGITAL SILENCE. Check macOS microphone access and MOTU routing before recording.')
    print('XRUNS:',d['stats']['xruns'])


def capture(mode,label):
    if shutil.disk_usage(ROOT).free < 2*1024**3:
        raise RuntimeError('Less than 2 GiB free; no take started. Preserve existing takes before continuing.')
    ports=cli('ports')
    if ports['resolution']['audio_device_id'] != META['device'] or ports['resolution']['gaps']:
        raise RuntimeError('Capture hardware mapping changed or is incomplete; no take started.')
    stamp=datetime.datetime.now().strftime('%Y%m%d-%H%M%S-%f')
    receipt=ROOT/'capture-receipts'/f'{stamp}.json';receipt.parent.mkdir(exist_ok=True)
    before={x['id'] for x in cli('list','clip')}
    for m in ['OSC','FILTER','ENV','EG2']:
        cli('set',META[m]['clip']+'/mute','false' if m==mode else 'true')
    args=['play','--from','0','--to',str(META[mode]['beats']),'--sample-rate','48000','--block','256']
    for t in META['tracks']:args+=['--record',t]
    print(f'Recording {mode}: {META[mode]["beats"]/2:.0f} seconds. All returns saved; monitoring off.',flush=True)
    try:
        d=cli(*args)
        wave_checks=[]
        for obj in cli('list','clip'):
            if obj['id'] not in before:
                clip=tomllib.loads((ROOT/'clips'/(obj['id']+'.toml')).read_text())
                if clip.get('kind')=='audio':
                    media=tomllib.loads((ROOT/'mediarefs'/(clip['media']+'.toml')).read_text())
                    check=inspect_wav(ROOT/'media'/(media['hash']+'.wav'),META[mode]['beats']*24000)
                    check.update(track=clip['track'],sha256=media['hash']);wave_checks.append(check)
                cli('set',obj['id']+'/name',f'{stamp} {label} {obj["name"]}')
        stats=d['stats']
        good=d['frames']==META[mode]['beats']*24000 and len(d.get('takes',[]))==15 and not any(stats.get(k,0) for k in ['xruns','midi_dropped','midi_late']) and d.get('capture_overruns',0)==0
        good=good and len(wave_checks)==15
        receipt.write_text(json.dumps(dict(label=label,mode=mode,complete=good,result=d,waves=wave_checks),indent=2)+'\n')
        main=next((x for x in wave_checks if x['track']==META['tracks'][0]),None)
        if not main or main['digital_silence']:print('MAIN AUDIO IS SILENT: check cabling, MIDI channel, level and microphone permission.')
        elif main['clipped']:print('MAIN AUDIO CLIPS: lower synth volume and repeat this take.')
        print('SAVED:',receipt.name,'COMPLETE' if good else 'NEEDS REVIEW (files retained)')
    finally:
        for m in ['OSC','FILTER','ENV','EG2']:cli('set',META[m]['clip']+'/mute','true')


def main():
    print('MS20 / K-2 MK II REFERENCE CAPTURE\n48 kHz; 15 mono returns; MASTER MUTED; all input monitoring OFF.\nMOTU MIDI OUT -> K-2 MIDI IN, MIDI channel 1. ES-3 outputs stay UNPATCHED.\n')
    print('First verify a real input signal and DC coupling. Then priority: D diagnostic -> 2 filters -> 1 oscillators -> 3 general envelopes.\n')
    while True:
        action=input('L=levels  D=EG2 diagnostic(60s)  2=filters(30s)  1=oscillators(30s)  3=general envelopes(40s)  Q=quit: ').strip().upper()
        if action=='Q':return
        try:
            if action=='L':levels()
            elif action in ['1','2','3','D']:
                mode={'1':'OSC','2':'FILTER','3':'ENV','D':'EG2'}[action]
                label=input('Take label (oscillator/waveform, filter revision/settings, or EG settings): ').strip()
                if not label:
                    print('A label is required; no recording started.');continue
                input('Set panel, photograph it, then press Return to record: ')
                capture(mode,label)
        except (RuntimeError,ValueError,KeyError) as exc:
            print('STOP / CHECK:',exc)


if __name__=='__main__':main()
