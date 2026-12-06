import numpy as np,sys
exec(open('brk.py').read().split("rms=np.sqrt")[0].replace('filter.f32',sys.argv[1]))
from scipy.ndimage import uniform_filter1d
seg_off=D.mean(1,keepdims=True)
Ds=D-seg_off
sm=uniform_filter1d(Ds,7,axis=1,mode='nearest')
f=lambda X: np.sqrt((X**2).mean(1)).mean()
print('total',f(D),'no-level',f(Ds),'rough-only',f(Ds-sm),'smooth-shape',f(sm))
meta=np.array(meta)
for mode in (0x10,0x20,0x40):
    k=meta[:,0]==mode
    print(f'{mode:02x} total {f(D[k]):.2f} nolevel {f(Ds[k]):.2f} rough {f((Ds-sm)[k]):.2f} level-rms {np.sqrt((seg_off[k]**2).mean()):.2f}')
    print('  level by fc:',' '.join(f'{seg_off[k&(meta[:,2]==q)].mean():+.1f}' for q in sorted(set(meta[:,2]))))
    print('  level by res:',' '.join(f'{seg_off[k&(meta[:,1]==q)].mean():+.1f}' for q in range(16)))
