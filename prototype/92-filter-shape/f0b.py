# PROTOTYPE (issue 92): LP -3 dB / BP-peak cutoff per FC, oracle vs sidra, PSD normalised by HP@FC0.
import numpy as np, sys
N=2048; w=np.hanning(N); fs=985248 if sys.argv[1].startswith('0') else 1022727
def psd(x):
    acc=0;n=0
    for s in range(0,len(x)-N+1,N//4):
        seg=x[s:s+N]; acc=acc+abs(np.fft.rfft((seg-seg.mean())*w))**2; n+=1
    return acc/n
tag=sys.argv[1]; d=np.fromfile(f'.cache/diag92s/{tag}.f64').reshape(-1,2)
S={}
for l in open(f'.cache/diag92s/{tag}.segs'):
    st,ln,regs=l.split(); st,ln=int(st),int(ln); r=[int(x,16) for x in regs.split(',')]
    fc=(r[0x16]<<3)|(r[0x15]&7); rs=r[0x17]>>4; mode=r[0x18]&0x70
    S.setdefault((mode,rs,fc),[]).append((psd(d[st+1024:st+ln,0]),psd(d[st+1024:st+ln,1])))
f=np.fft.rfftfreq(N,1/fs)
# reference spectrum: HP at FC 0 averaged over RES 0..7
ref=[np.mean([S[(0x40,r,0)][0][i] for r in range(8)],0) for i in (0,1)]
def cut(H):
    # LP: first freq where |H|^2 falls 3 dB below its 300-800 Hz mean, interpolated in log f
    k=(f>300)&(f<800); pb=10*np.log10(H[k].mean()); h=10*np.log10(H)-pb
    sm=np.convolve(h,np.ones(3)/3,'same')
    for i in range(3,len(f)-1):
        if f[i]>300 and sm[i]<-3: 
            a,b=sm[i-1],sm[i]; t=(-3-a)/(b-a); return np.exp(np.log(f[i-1])+t*(np.log(f[i])-np.log(f[i-1])))
    return np.nan
print("RES 0..3 avg; LP -3dB cutoff")
for fc in range(0,2048,128):
    fc=min(fc,2047)
    vals=[]
    for rs in range(4):
        if (0x10,rs,fc) not in S: continue
        o,m=S[(0x10,rs,fc)][0]; vals.append((cut(o/ref[0]),cut(m/ref[1])))
    v=np.nanmean(np.array(vals),0)
    print(f"fc {fc:4d} oracle {v[0]:7.0f} sidra {v[1]:7.0f} ratio {v[1]/v[0]:.3f}")
v=[]
for rs in range(4):
    o,m=S[(0x10,rs,2047)][0]; v.append((cut(o/ref[0]),cut(m/ref[1])))
print("fc 2047", np.nanmean(np.array(v),0))
