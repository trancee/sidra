# PROTOTYPE: tabulate oracle pulse+tri OSC3 against the 12-bit AND (triangle; pulse all ones).
d={}
for l in open('prototype/94-pulse-tri/pulse_tri.txt'):
    a,o,n=map(int,l.split()); d[a]=o
import sys
lo,hi=int(sys.argv[1]),int(sys.argv[2])
for a in sorted(d):
    if lo<=a<hi and (d[a] or (a>>4)!=0):
        andhi=a>>4
        print(f"{a:012b} and>>4 {andhi:08b} osc3 {d[a]:08b} {'=' if d[a]==andhi else ''}")
