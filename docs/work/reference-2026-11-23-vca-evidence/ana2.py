import sys, numpy as np
exec(open("ana.py").read().split("for p in")[0])
for p in sys.argv[1:]:
    m,n=load(p)
    t=np.arange(0.0402,0.12,1/400000)
    for c in (1,2):
        a=np.interp(t,m[:,0],m[:,c]); b=np.interp(t,n[:,0],n[:,c])
        d=a-b
        k=int(400000*0.002)
        lp=np.convolve(d,np.ones(k)/k,mode="same")
        out=[]
        for tt in np.arange(0.042,0.12,0.004):
            i=int((tt-0.0402)*400000)
            out.append("%.3f:%+.1e"%(tt,lp[i]))
        print(p,c," ".join(out))
