import sys, numpy as np
for f in sys.argv[1:]:
    d=np.loadtxt(f); t=d[:,0]; r=d[:,1]
    lv=10.5
    i=np.where((r[:-1]>lv)&(r[1:]<=lv))[0]
    c=t[i]+(t[i+1]-t[i])*(r[i]-lv)/(r[i]-r[i+1])
    p=np.diff(c)
    # bottom per cycle
    print(f, "n",len(p), "periods", " ".join("%.10e"%x for x in p[-6:]), "mean(last %d) %.10e"%(len(p)-1, p[1:].mean() if len(p)>1 else 0), "min %.6f max %.6f"%(r[len(r)//3:].min(), r[len(r)//3:].max()))
    # 10-90 rise
    up1=np.where((r[:-1]<8.1)&(r[1:]>=8.1))[0]; up2=np.where((r[:-1]<12.9)&(r[1:]>=12.9))[0]
    x=lambda i,l: t[i]+(t[i+1]-t[i])*(l-r[i])/(r[i+1]-r[i])
    if len(up1) and len(up2): print("   rise %.4f us"%((x(up2[-1],12.9)-x(up1[-1],8.1))*1e6))
