import numpy as np
exec(open('hf.py').read().split('meta=[];D=[]')[0])
for target in (0,128,256):
    A=[];B=[]
    for st,ln,regs in segs[1:]:
        st,ln=int(st),int(ln); r=[int(x,16) for x in regs.strip('[]\n').split(',')]
        fc=(r[0x16]<<3)|(r[0x15]&7); mode=r[0x18]&0x70
        if mode==0x10 and fc==target:
            a,b,c=spec(o[st+1024:st+ln],m[st+1024:st+ln]); n=len(range(0,ln-1024-S+1,H))
            A.append(a/n);B.append(b/n)
    A=np.mean(A,0);B=np.mean(B,0)
    print(f"fc {target}: oracle |X|^2 bins 1,10,20,30,40:",[f"{A[i]:.3g}" for i in (0,9,19,29,39)]," quant floor ~",2048*0.375/12)
