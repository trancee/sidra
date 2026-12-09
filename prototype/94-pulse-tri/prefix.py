# PROTOTYPE: is OSC3 always the AND's top bits down to some cut p (a prefix mask)?
d={}
for l in open('prototype/94-pulse-tri/pulse_tri.txt'):
    a,o,n=map(int,l.split()); d[a]=(o,n)
bad=0; cuts={}
for a,(o,n) in d.items():
    h=a>>4
    ps=[p for p in range(9) if o==h & ~((1<<p)-1) & 0xFF]
    if not ps: bad+=1; print(f"not prefix {a:012b} {o:08b}")
    else: cuts[a]=min(ps)
print("non-prefix keys",bad,"of",len(d))
