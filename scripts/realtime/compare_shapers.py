import numpy as np, sys, subprocess, os
D=os.environ.get('SHAPER_DIR', os.path.expanduser('~/.cache/ms20-rt-vco-hi-2/windows/shapers/'))
PRE=os.environ.get('PREROLL','0.5')
R=os.path.expanduser('~/.cache/ms20-target-rt-vco-hi-2/release/examples/shaper_render')
CV={1:1.046053959761812,2:2.094121552509382,3:4.191404469946773,4:8.379586329380327}
# ngspice column of each waveform (wrdata pairs -> index into values)
COLS={'vco1':{'saw':2,'triangle':3,'pulse':5},'vco2':{'saw':2,'pulse':4}}
MODEL={'saw':3,'triangle':4,'pulse':5}
def ng_period(t,y):
    i=np.where((y[:-1]>10.5)&(y[1:]<=10.5))[0]; c=t[i]+(t[i+1]-t[i])*(y[i]-10.5)/(y[i]-y[i+1])
    return c
def fourier_pl(t,y,a,period,n):
    k=(t>a)&(t<a+period); tt=np.concatenate([[a],t[k],[a+period]]); yy=np.interp(tt,t,y)
    t0,t1,y0,y1=tt[:-1],tt[1:],yy[:-1],yy[1:]; m=t1>t0; t0,t1,y0,y1=t0[m],t1[m],y0[m],y1[m]
    b=(y1-y0)/(t1-t0); out=[]
    for h in range(1,n+1):
        w=2*np.pi*h/period
        F=lambda tv,yv: np.exp(-1j*w*tv)*(yv/(-1j*w)+b/w**2)
        out.append(abs((F(t1,y1)-F(t0,y0)).sum()*2/period))
    return np.array(out)
def fourier_ls(t,y,period,n):
    cols=[np.ones_like(t)]
    for h in range(1,n+1):
        w=2*np.pi*h/period; cols+= [np.cos(w*t), np.sin(w*t)]
    A=np.array(cols).T; c,*_=np.linalg.lstsq(A,y,rcond=None)
    return np.hypot(c[1::2],c[2::2])
def duty(t,y,period,a):
    k=(t>a)&(t<a+period); mid=0.5*(y.max()+y.min())
    tt=t[k]; yy=y[k]; hi=np.trapezoid((yy>mid).astype(float),tt)/(tt[-1]-tt[0])
    return hi
worst={}
for case in sys.argv[1:]:
    vco,sec,c=case.split('-')[:3]; pw=float(case.split('pw')[1]) if 'pw' in case else 0.0
    d=np.loadtxt(D+case+'.txt'); t=d[:,0]; v=d[:,1::2]
    k=np.concatenate([[True],np.diff(t)>0]); t=t[k]; v=v[k]
    cr=ng_period(t,v[:,0]); period=(cr[-1]-cr[0])/(len(cr)-1); a=cr[-2]
    out=f'/tmp/claude-1000/-home-idlewile--t3-worktrees-ms20-circuit-t3-7bcad213/7d4148b6-24d8-4905-aae9-d65113281724/scratchpad/{case}-model.txt'
    p=subprocess.run([R,vco,sec[0] if False else sec,f'{CV[int(c[1])]:.15e}',str(pw),PRE,'0.25',out],capture_output=True,text=True,check=True)
    mp=float(p.stderr.split('period ')[1].split()[0]); m=np.loadtxt(out)
    n=min(20,int(20000*period))
    for wave,col in COLS[vco].items():
        hn=fourier_pl(t,v[:,col],a,period,n)
        mt=m[:,0]; my=m[:,MODEL[wave]]
        # whole periods of the model
        N=int((mt[-1]-mt[0])/mp); kk=mt<mt[0]+N*mp
        hm=fourier_ls(mt[kk],my[kk],mp,n)
        db=20*np.log10(hm/hn); ref=hn.max(); use=hn>ref*1e-3
        w=np.abs(db[use]).max()
        worst[wave]=max(worst.get(wave,0),w)
        extra=''
        if wave=='pulse':
            extra=f'; duty ngspice {duty(t,v[:,col],period,a):.5f} model {duty(mt[kk],my[kk],mp,mt[0]):.5f}'
        print(f'{case} {wave}: harmonics 1-{n} within {w:.4f} dB (of {use.sum()} above -60 dB); fundamental ngspice {hn[0]:.5f} V model {hm[0]:.5f} V{extra}')
        print('    dB per harmonic:', ' '.join(f'{x:+.3f}' for x in db[:12]))
print('worst', {k:round(v,4) for k,v in worst.items()})
