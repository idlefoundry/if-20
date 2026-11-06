from pathlib import Path
import runpy,tempfile,struct,math
r=Path.home()/'Documents/MS20 Reference 2026-11-06'
f=runpy.run_path(str(r/'capture.py'))['inspect_wav']
p=next((r/'media').glob('*.wav'));data=p.read_bytes();assert f(p,96000)['digital_silence']
with tempfile.TemporaryDirectory(prefix='ms20-wav-check-') as t:
 q=Path(t)/'bad.wav'
 for raw,n in [(data[:-4],96000),(data,96001)]:
  q.write_bytes(raw)
  try:f(q,n)
  except ValueError:pass
  else:raise AssertionError('bad WAV passed')
 idx=data.index(b'data')+8;q.write_bytes(data[:idx]+struct.pack('<f',math.nan)+data[idx+4:])
 try:f(q,96000)
 except ValueError:pass
 else:raise AssertionError('NaN passed')
print('Real 96000-frame mono float WAV checked; truncation, short input and NaN rejected.')
