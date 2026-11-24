import sys, numpy as np
def load(p):
    m=[];n=[]
    for line in open(p):
        k,t,a,b=line.split()
        (m if k=="m" else n).append((float(t),float(a),float(b)))
    return np.array(m),np.array(n)
for p in sys.argv[1:]:
    m,n=load(p)
    t=np.arange(0.05,0.07,1/400000)
    for c in (1,2):
        a=np.interp(t,m[:,0],m[:,c]); b=np.interp(t,n[:,0],n[:,c])
        for w0 in (0.05,0.055,0.06,0.065):
            s=(t>=w0)&(t<w0+0.005)
            print(p,c,w0,"mean m %.3e n %.3e  rms m %.4e n %.4e  lvl %+.4f dB  diff-mean %.3e" % (a[s].mean(),b[s].mean(),np.sqrt((a[s]**2).mean()),np.sqrt((b[s]**2).mean()),20*np.log10(np.sqrt((a[s]**2).mean())/np.sqrt((b[s]**2).mean())),(a[s]-b[s]).mean()))
