# PROTOTYPE: LP feasibility of compact linear survival rules for pulse+tri OSC3 bits 11..4.
# Bit i (set in the AND) survives iff sum_d w[d]*z(i+d) + b[i] > 0, z = 1 for a set bit, else 0.
# Variants: shared (translation-invariant) weights vs per-bit; cascade = only bits whose set
# higher bits all survived are constrained (others follow by the prefix rule).
import numpy as np, sys
from scipy.optimize import linprog
d={}
for l in open('prototype/94-pulse-tri/pulse_tri.txt'):
    a,o,n=map(int,l.split()); d[a]=(o<<4,n)
def rows(cascade):
    R=[]
    for a,(o,n) in d.items():
        for i in range(4,12):
            if not a>>i&1: continue
            if cascade and any((a>>j&1) and not (o>>j&1) for j in range(i+1,12)): continue
            R.append((a,i,1 if o>>i&1 else -1,n))
    return R
def solve(R,shared,split_sign):
    # features: for d in -11..11 excluding 0: ones weight and (optionally) zeros weight separately
    D=[x for x in range(-11,12) if x]
    nf=len(D)*(2 if split_sign else 1)
    def feat(a,i):
        f=np.zeros((8 if not shared else 1, nf))
        row=0 if shared else i-4
        for k,x in enumerate(D):
            j=i+x
            if 0<=j<12:
                z=a>>j&1
                if split_sign: f[row,k+(0 if z else len(D))]=1
                else: f[row,k]=1 if z else -1
        return f.ravel()
    nw=(1 if shared else 8)*nf
    A=[];bv=[]
    for a,i,y,n in R:
        bias=np.zeros(8); bias[i-4]=1
        x=np.concatenate([feat(a,i),bias])
        A.append(-y*x); bv.append(-1.0)  # y*(w.x+b) >= 1
    A=np.array(A); nv=A.shape[1]
    # minimise L1 slack: variables [w, s], A w - s <= -1, s>=0
    m=len(R)
    Afull=np.hstack([A,-np.eye(m)])
    c=np.concatenate([np.zeros(nv),np.ones(m)])
    res=linprog(c,A_ub=Afull,b_ub=bv,bounds=[(-1e3,1e3)]*nv+[(0,None)]*m,method='highs')
    s=res.x[nv:]
    wrong=sum(n for (a,i,y,n),si in zip(R,s) if si>=1-1e-6)
    return res.fun, sum(si>1e-6 for si in s), wrong, res.x[:nv]
for cascade in (False,True):
    R=rows(cascade)
    for shared in (True,False):
        for split in (False,True):
            f,k,w,_=solve(R,shared,split)
            print(f"cascade={cascade} shared={shared} split_sign={split}: slack {f:.2f} violated {k} misclassified rows(samples) {w}")

# Narrower: shared weights over zeros only (current Pulldown structure, free shape) and/or one bias.
def solve2(R, ones, perbit, maxd=11):
    D=[x for x in range(-maxd,maxd+1) if x]
    blocks=2 if ones else 1
    nf=len(D)*blocks; nb=8 if perbit else 1
    A=[]
    for a,i,y,n in R:
        f=np.zeros(nf+nb)
        for k,x in enumerate(D):
            j=i+x
            if 0<=j<12:
                if not a>>j&1: f[k]=-1           # a zero pulls down
                elif ones: f[len(D)+k]=1          # a one holds up
        f[nf+(i-4 if perbit else 0)]=1
        A.append(-y*f)
    A=np.array(A); m=len(R); nv=A.shape[1]
    res=linprog(np.concatenate([np.zeros(nv),np.ones(m)]),A_ub=np.hstack([A,-np.eye(m)]),b_ub=-np.ones(m),
                bounds=[(-1e3,1e3)]*nv+[(0,None)]*m,method='highs')
    s=res.x[nv:]
    return sum(n for (a,i,y,n),si in zip(R,s) if si>=1-1e-6), res.x[:nv], D
R=rows(False)
for ones in (False,True):
    for perbit in (False,True):
        for maxd in (11,4,2):
            w,x,D=solve2(R,ones,perbit,maxd)
            print(f"ones={ones} perbit_bias={perbit} reach={maxd}: misclassified samples {w}")
w,x,D=solve2(R,True,True)
print("zeros pull by d:",{d:round(v,2) for d,v in zip(D,x[:len(D)])})
print("ones hold by d:",{d:round(v,2) for d,v in zip(D,x[len(D):2*len(D)])})
print("bias bits 4..11:",[round(v,2) for v in x[2*len(D):]])
