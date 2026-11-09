import numpy as np, sys
S='/tmp/claude-1000/-home-idlewile--t3-worktrees-ms20-circuit-t3-7bcad213/7d4148b6-24d8-4905-aae9-d65113281724/scratchpad/'
def cross(t,y,l,up):
    i=np.where((y[:-1]<l)&(y[1:]>=l))[0] if up else np.where((y[:-1]>l)&(y[1:]<=l))[0]
    return t[i]+(t[i+1]-t[i])*(l-y[i])/(y[i+1]-y[i])
def up16(t,y):
    # band-limited 16x interpolation of a uniformly sampled record (FFT zero padding)
    n=len(y); Y=np.fft.rfft(y); Z=np.zeros(16*n//2+1,complex); Z[:len(Y)]=Y; z=np.fft.irfft(Z,16*n)*16
    return t[0]+np.arange(16*n)*(t[1]-t[0])/16, z
case=sys.argv[1]; vco=case.split('-')[0]; pc=5 if vco=='vco1' else 4; ref=float(sys.argv[2])
d=np.loadtxt('windows/shapers/long/'+case+'.txt'); t=d[:,0]; v=d[:,1::2]; k=np.concatenate([[True],np.diff(t)>0]); t=t[k]; v=v[k]
m=np.loadtxt(S+case+'-model.txt')
mt,mp=up16(m[:,0],m[:,5]); _,mr=up16(m[:,0],m[:,1]); _,ms=up16(m[:,0],m[:,3])
for name,(tt,ramp,saw,out) in {'ngspice':(t,v[:,0],v[:,2],v[:,pc]),'model':(mt,mr,ms,mp)}.items():
    rs=cross(tt,ramp,10.5,True); sc=cross(tt,saw,ref,False)
    fall=[np.median([x-rs[rs<x][-1] for x in cross(tt,out,l,False) if (rs<x).any()])*1e6 for l in [0.8,0.4,0,-0.4,-0.8]]
    rise=[np.median([x-sc[sc<x][-1] for x in cross(tt,out,l,True) if (sc<x).any()])*1e6 for l in [-0.8,-0.4,0,0.4,0.8]]
    print(f'{case} {name}: falling 0.8..-0.8 V at {", ".join(f"{x:.2f}" for x in fall)} us after the reset; rising -0.8..0.8 V at {", ".join(f"{x:.2f}" for x in rise)} us after the saw falls through the reference')
