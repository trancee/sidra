#!/bin/zsh
# PROTOTYPE (issue 115): aggregate regime.py over the filtered subtunes.
cd /Users/grosswilerp/Projects/sidra
while read t s; do .tools/venv/bin/python3 /tmp/p115/regime.py /tmp/p115/$t-$s.dump /tmp/p115/$t-$s 2>/dev/null | grep -E "^  [A-Za-z+]+ " | sed "s/^/$t-$s /"; done < /tmp/p115/f40.txt > /tmp/p115/regall.txt
.tools/venv/bin/python3 - <<'PY'
import re,collections
agg=collections.defaultdict(lambda:[0,0.0,0.0])
for l in open('/tmp/p115/regall.txt'):
    m=re.match(r"\S+ +(\S+) +(r\s*\d+-\d+) +(fc\s*\d+-\d+) +n=\s*(\d+) full (\S+) nofilt (\S+)",l)
    if not m: continue
    k=(m[1],m[2].replace(' ',''),m[3].replace(' ','')); n=int(m[4]); a=agg[k]; a[0]+=n; a[1]+=n*float(m[5]); a[2]+=n*float(m[6])
tot=sum(v[0] for v in agg.values())
print(f"{'regime':30} {'frames':>7} {'share':>6} {'full':>5} {'nofilt':>6} {'excess':>6} {'excess·share':>12}")
for k,(n,f,nf) in sorted(agg.items(),key=lambda kv:-(kv[1][1]-kv[1][2])):
    print(f"{' '.join(k):30} {n:7d} {n/tot:6.1%} {f/n:5.2f} {nf/n:6.2f} {(f-nf)/n:+6.2f} {(f-nf)/tot:+12.3f}")
PY
