import numpy as np, sys, math
D=sys.argv[1] if len(sys.argv) > 1 else '.'
D=D.rstrip('/') + '/'
def load(p, ngspice):
    d=np.loadtxt(p)
    if ngspice:  # wrdata: pairs (t, v) per vector
        t=d[:,0]; v=d[:,1::2]
    else:
        t=d[:,0]; v=d[:,1:]
    k=np.concatenate([[True],np.diff(t)>0]); return t[k], v[k]
def fit(t, y, t0):
    k=t>t0; t=t[k]; y=y[k]
    v1=y[-1]; v0=np.interp(t0+1e-5,t,y)
    left=(v1-y)/(v1-v0)
    m=(left>=0.05)&(left<=0.8)
    a,b=np.polyfit(t[m],np.log(left[m]),1)
    start=t[np.argmax(np.abs(y-v0)>0.01*abs(v1-v0))]
    return -1/a, start-t0, v0, v1
for pos, on_b in [('0',None),('05',None),('1',None)]:
    try:
        tm,vm=load(D+f'm{pos}.txt',False); tn,vn=load(D+f'p{pos}.txt',True)
    except Exception as e:
        print(pos,'missing',e); continue
    # on_b: the model's last switch time = first time after which key24... take from model file: max t gap? use known schedule from deck: find from model data where storage starts moving after off
    # infer on_b as tn of the PWL: parse deck
    cir=open(D+f'p{pos}.cir').read()
    pw=[l for l in cir.splitlines() if l.startswith('v_key_b')][0]
    on_b=float(pw.split('PWL(')[1].split()[2])+5e-6
    taum,sm,v0m,v1m=fit(tm,vm[:,0],on_b); taun,sn,v0n,v1n=fit(tn,vn[:,0],on_b)
    k=(tn>on_b)&(tn<tn[-1])
    diff=np.interp(tn[k],tm,vm[:,0])-vn[k,0]
    print(f"portamento {pos}: tau model {taum:.6e} ngspice {taun:.6e} ({100*(taum/taun-1):+.3f} %); start after key 24 model {sm*1e3:.4f} ms ngspice {sn*1e3:.4f} ms; step {v0n:.4f} to {v1n:.4f} V (model {v0m:.4f} to {v1m:.4f}); largest difference {np.abs(diff).max()*1e3:.3f} mV")
