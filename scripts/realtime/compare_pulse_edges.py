import numpy as np, sys, os
S='/tmp/claude-1000/-home-idlewile--t3-worktrees-ms20-circuit-t3-7bcad213/7d4148b6-24d8-4905-aae9-d65113281724/scratchpad/'
D=os.environ.get('SHAPER_DIR', os.path.expanduser('~/.cache/ms20-rt-vco-hi-2/windows/shapers/long/'))
def cross(t,y,lvl,down):
    i=np.where((y[:-1]>lvl)&(y[1:]<=lvl))[0] if down else np.where((y[:-1]<lvl)&(y[1:]>=lvl))[0]
    return t[i]+(t[i+1]-t[i])*(y[i]-lvl)/(y[i]-y[i+1])
for case in sys.argv[1:]:
    vco=case.split('-')[0]; pc=5 if vco=='vco1' else 4
    d=np.loadtxt(D+case+'.txt'); t=d[:,0]; v=d[:,1::2]; k=np.concatenate([[True],np.diff(t)>0]); t=t[k]; v=v[k]
    m=np.loadtxt(S+case+'-model.txt'); mt=m[:,0]
    for name,(tt,ramp,pulse) in {'ngspice':(t,v[:,0],v[:,pc]),'model':(mt,m[:,1],m[:,5])}.items():
        r=cross(tt,ramp,10.5,True); P=np.mean(np.diff(r))
        up=cross(tt,pulse,0.0,False); dn=cross(tt,pulse,0.0,True)
        # phase of each edge after the preceding ramp crossing, as a fraction of the period
        ph=lambda e: np.array([(x-r[r<x][-1])/P for x in e if (r<x).any()])
        print(f'{case} {name}: period {P*1e6:.3f} us; rising edges at {np.mean(ph(up)):.6f}, falling at {np.mean(ph(dn)):.6f} of the period (spread {np.std(ph(up)):.1e}, {np.std(ph(dn)):.1e})')
