import numpy as np, sys, os
W='/home/idlewile/.cache/ms20-rt-vco-hi-2/'
cases={l.split()[0]:l.split() for l in open(W+'windows/cases.txt')}
def per(p):
    d=np.loadtxt(p); t=d[:,0]; r=d[:,1]
    i=np.where((r[:-1]>10.5)&(r[1:]<=10.5))[0]; c=t[i]+(t[i+1]-t[i])*(r[i]-10.5)/(r[i]-r[i+1])
    return (c[-1]-c[-9])/8, np.std(np.diff(c)[-8:]), len(t)
for k in (0,6):
    mp=float(cases[f'vco1-{k}'][3])
    for lab,p in (('windows /2000',W+f'windows/vco1-{k}.txt'),('windows /20000',W+f'omarchy/win/vco1-{k}-fine.txt'),
                  ('windows /2000 chgtol',W+f'omarchy/win/vco1-{k}-ch.txt'),('windows /20000 chgtol',W+f'omarchy/win/vco1-{k}-fine-ch.txt'),
                  ('omarchy /2000',W+f'omarchy/vco1-{k}.txt'),('omarchy /20000',W+f'omarchy/vco1-{k}-fine.txt')):
        if not os.path.exists(p): print(f"vco1-{k} {lab:22s} (not run)"); continue
        P,s,n=per(p)
        print(f"vco1-{k} {lab:22s} {P:.10e} scatter {s:.1e} rows {n:7d}  core-ngspice {1200*np.log2(P/mp):+.5f} cents")
