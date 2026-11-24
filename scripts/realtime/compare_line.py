import numpy as np, sys
# offline: t cv storage gate detect hbase trig (t from 0 = 1 s after rest)
# ngspice wrdata pairs, absolute time: cv storage gate detect hbase trig
m=np.loadtxt(sys.argv[1]); n=np.loadtxt(sys.argv[2])
tn=n[:,0]-1.0; vn=n[:,1::2]; k=np.concatenate([[True],np.diff(tn)>0]); tn=tn[k]; vn=vn[k]
tm=m[:,0]; vm=m[:,1:]; k=np.concatenate([[True],np.diff(tm)>0]); tm=tm[k]; vm=vm[k]
ev=[float(e.split(':')[0]) for e in open(sys.argv[3]).read().split()[:-1]]
def edges(t,y,th):
    s=y>th; i=np.flatnonzero(np.diff(s.astype(int)))
    return [t[j]+(t[j+1]-t[j])*(th-y[j])/(y[j+1]-y[j]) for j in i]
# CV after each event: largest difference in the window, and the glide's 1 % start
for a,b in zip(ev, ev[1:]+[tn[-1]]):
    w=(tn>a)&(tn<b)
    d=np.interp(tn[w],tm,vm[:,0])-vn[w,0]
    print(f'from {a:6.3f} s: largest CV difference {np.abs(d).max()*1e3:7.3f} mV (at {(tn[w][np.argmax(np.abs(d))]-a)*1e3:8.3f} ms); end {vn[w,0][-1]:.5f} V')
gm=edges(tm,vm[:,2]-(vm[:,1]-4),0); gn=edges(tn,vn[:,2]-(vn[:,1]-4),0)
print('hold edges (gate against C6 - 4 V), count', len(gm), len(gn))
for x,y in zip(gm,gn): print(f'  device {x*1e3:10.4f} ms ngspice {y*1e3:10.4f} ms ({(x-y)*1e6:+8.2f} us)')
tm2=edges(tm,vm[:,5],2.5); tn2=edges(tn,vn[:,5],2.5)
print('trigger edges', [(round(x*1e3,4),round((x-y)*1e6,2)) for x,y in zip(tm2,tn2)], len(tm2), len(tn2))
print('hold edges matched by nearest, after 0.2 s:')
gn=np.array(gn)
worst=0
for x in gm:
    if x<0.2: continue
    j=np.argmin(np.abs(gn-x)); d=(x-gn[j])*1e6
    print(f'  device {x*1e3:10.4f} ms, ngspice {gn[j]*1e3:10.4f} ms ({d:+8.2f} us)')
