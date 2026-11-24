import numpy as np
W='/home/idlewile/.cache/ms20-rt-vco-hi-2/windows/'
cases=[l.split() for l in open(W+'cases.txt') if l.startswith(__import__('sys').argv[1])]
def fourier(t,y,a,T,n):
    w=2*np.pi*n/T
    k=(t>a)&(t<a+T)
    tt=np.concatenate([[a],t[k],[a+T]]); yy=np.interp(tt,t,y)
    t0,t1,y0,y1=tt[:-1],tt[1:],yy[:-1],yy[1:]
    h=t1-t0; m=h>0; t0,t1,y0,y1,h=t0[m],t1[m],y0[m],y1[m],h[m]
    b=(y1-y0)/h
    F=lambda t,yv: np.exp(-1j*w*t)*(yv/(-1j*w)+b/w**2)
    return abs((F(t1,y1)-F(t0,y0)).sum())*2/T
flat=0; roll=0
for name,hz,cur,mp in cases:
    d=np.loadtxt(W+name+'.txt'); t=d[:,0]; r=d[:,1]
    i=np.where((r[:-1]>10.5)&(r[1:]<=10.5))[0]; c=t[i]+(t[i+1]-t[i])*(r[i]-10.5)/(r[i]-r[i+1])
    T=(c[-1]-c[-9])/8; a=c[-2]
    x=np.loadtxt(W+'model-'+name+'.txt')[2400:]; fs=48000; f=1/float(mp)
    n_=len(x); k=np.arange(n_); w=0.5-0.5*np.cos(2*np.pi*(k+0.5)/n_)
    line=f"{name} {float(hz):9.3f}:"
    for n in range(1,21):
        if n*f>=20000: break
        ph=2*np.pi*n*f*k/fs
        A=2*abs(np.sum(w*x*np.exp(-1j*ph)))/w.sum()
        R=fourier(t,r,a,T,n)
        db=20*np.log10(A/R)
        if n*f<16000: flat=max(flat,abs(db))
        else: roll=max(roll,abs(db))
        line+=f" {n}:{db:+.4f}"
    print(line)
print(f"below 16 kHz within {flat:.4f} dB; 16 to 20 kHz within {roll:.3f} dB")
