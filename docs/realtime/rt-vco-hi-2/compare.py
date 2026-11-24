import numpy as np, re, sys
W='/home/idlewile/.cache/ms20-rt-vco-hi-2/windows/'
cases=[l.split() for l in open(W+'cases.txt')]
off={}
for sec in ('vco1','vco2'):
    for l in open(W+f'offline-{sec}.txt'):
        m=re.match(r'(\S+) A: (\S+) s .*bottom (\S+) top (\S+) rise (\S+) us',l)
        off[(sec,m.group(1))]=tuple(float(m.group(k)) for k in (2,3,4,5))
print("case      Hz         core-ngspice(c)  offline-ngspice(c)  bottom(mV)  top(mV)  rise(ns)  periods")
worst=[0,0,0,0,0]
for name,hz,cur,mp in cases:
    d=np.loadtxt(W+name+'.txt'); t=d[:,0]; r=d[:,1]
    lv=10.5
    i=np.where((r[:-1]>lv)&(r[1:]<=lv))[0]
    c=t[i]+(t[i+1]-t[i])*(r[i]-lv)/(r[i]-r[i+1])
    P=8
    per=(c[-1]-c[-1-P])/P
    a,b=c[-2],c[-1]; k=(t>=a)&(t<=b); seg=r[k]; ts=t[k]
    bot,top=seg.min(),seg.max()
    def up(l):
        j=np.where((seg[:-1]<l)&(seg[1:]>=l))[0][0]
        return ts[j]+(ts[j+1]-ts[j])*(l-seg[j])/(seg[j+1]-seg[j])
    rise=up(12.9)-up(8.1)
    sec=name.split('-')[0]
    o=off[(sec,cur)]
    core=1200*np.log2(per/float(mp)); offc=1200*np.log2(per/o[0])
    f=[core,offc,(o[1]-bot)*1e3,(o[2]-top)*1e3,(o[3]*1e-6-rise)*1e9]
    worst=[max(w,abs(x)) for w,x in zip(worst,f)]
    print(f"{name}  {float(hz):10.3f}  {f[0]:+.5f}  {f[1]:+.5f}  {f[2]:+.4f}  {f[3]:+.4f}  {f[4]:+.3f}  {len(c)-1}")
print("worst", ["%.5f"%w for w in worst])
