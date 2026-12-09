# PROTOTYPE: OSC3 SNR (gain/offset matched, sample-weighted) of a family's predictions.
import numpy as np
d={}
for l in open('prototype/94-pulse-tri/pulse_tri.txt'):
    a,o,n=map(int,l.split()); d[a]=(o,n)
keys=sorted(d); ref=np.array([d[a][0] for a in keys],float); wts=np.array([d[a][1] for a in keys],float)
def snr(pred):
    m=np.array([pred[a] for a in keys],float)
    W=wts.sum(); mr=(wts*ref).sum()/W; mm=(wts*m).sum()/W
    dr,dm=ref-mr,m-mm
    vm=(wts*dm*dm).sum(); g=(wts*dr*dm).sum()/vm if vm else 0
    res=(wts*(dr-g*dm)**2).sum()
    return 10*np.log10((wts*dr*dr).sum()/res)
def family(sa,fa,sb,fb,t0,t1=0,tm=0):
    out={}
    for a in keys:
        o=0
        for i in range(4,12):
            if not a>>i&1: continue
            pull=sum(sa*fa**(j-i-1) for j in range(i+1,12) if not a>>j&1)+sum(sb*fb**(i-j-1) for j in range(i) if not a>>j&1)
            if pull < t0+t1*(i-4)+(tm if i==11 else 0): o|=1<<(i-4)
        out[a]=o
    return out
if __name__=='__main__':
    print("plain AND", snr({a:a>>4 for a in keys}))
    print("all zero errors->1 wrong MSB sample budget: var", ((wts*(ref-(wts*ref).sum()/wts.sum())**2).sum()/wts.sum()))
    print("slope+msb (LP) ", snr(family(47.47,0.98,39.18,0.88,117.85,-2.38,-1.93)))
    print("slope (LP)     ", snr(family(39.68,0.98,32.71,0.88,99.08,-2.23)))
    print("flat (LP)      ", snr(family(15.84,0.96,13.36,0.9,38.37)))
