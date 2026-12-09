# PROTOTYPE (issue 92): loss ceiling if a subset's level or shape error vanished.
import numpy as np
exec(open('prototype/92-filter-shape/brk.py').read().split("print(\"loss\"")[0].replace("sys.argv[1:]","['0_3','1_3']"))
def loss(Dx): return np.sqrt((Dx**2).mean(1)).mean()
base=loss(D); print(f"base {base:.3f}")
def show(name,k,kind):
    X=D.copy()
    if kind=='level': X[k]-=L[k][:,None]
    elif kind=='shape': X[k]=L[k][:,None]
    else: X[k]=0
    print(f"{name:40s} {kind:5s} -> {loss(X):.3f} (gain {base-loss(X):.3f})")
LP,BP,HP=mode==0x10,mode==0x20,mode==0x40
show("all",np.ones(len(D),bool),'level')
show("all",np.ones(len(D),bool),'shape')
show("LP fc<=512",LP&(fc<=512),'all')
show("LP fc<=512",LP&(fc<=512),'shape')
show("LP fc<=512",LP&(fc<=512),'level')
show("fc>=1536 all modes",fc>=1536,'level')
show("HP/BP fc>=1536",(HP|BP)&(fc>=1536),'level')
show("res>=14",res>=14,'shape')
show("res>=13",res>=13,'shape')
show("res>=8 level",res>=0,'level')
# res-pattern level: remove the per-(mode,res) mean level only
X=D.copy()
for mv in set(mode):
    for rv in set(res):
        k=(mode==mv)&(res==rv); X[k]-=L[k].mean()
print(f"remove per-(mode,res) mean level -> {loss(X):.3f}")
X=D.copy()
for mv in set(mode):
    for fv in set(fc):
        k=(mode==mv)&(fc==fv); X[k]-=L[k].mean()
print(f"remove per-(mode,fc) mean level -> {loss(X):.3f}")
X=D.copy()
for mv in set(mode):
    for fv in set(fc):
        k=(mode==mv)&(fc==fv); X[k]-=D[k].mean(0)
print(f"remove per-(mode,fc) mean residual vector -> {loss(X):.3f}")
X=D.copy()
for mv in set(mode):
    for rv in set(res):
        k=(mode==mv)&(res==rv); X[k]-=D[k].mean(0)
print(f"remove per-(mode,res) mean residual vector -> {loss(X):.3f}")
