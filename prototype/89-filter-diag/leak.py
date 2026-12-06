import numpy as np
exec(open('hf.py').read().split('meta=[];D=[]')[0])
d=np.fromfile('direct.f32',dtype=np.float32).reshape(-1,2).astype(float)
for target_mode,target in ((0x10,0),(0x10,128),(0x20,0)):
    A=[];B=[];Dd=[];Dm=[]
    for st,ln,regs in segs[1:]:
        st,ln=int(st),int(ln); r=[int(x,16) for x in regs.strip('[]\n').split(',')]
        fc=(r[0x16]<<3)|(r[0x15]&7); mode=r[0x18]&0x70; res=r[0x17]>>4
        if mode==target_mode and fc==target and res==0:
            a,b,c=spec(o[st+1024:st+ln],m[st+1024:st+ln]); A.append(a);B.append(b)
            a,b,c=spec(d[st+1024:st+ln,0],d[st+1024:st+ln,1]); Dd.append(a);Dm.append(b)
    A,B,Dd,Dm=[np.mean(x,0) for x in (A,B,Dd,Dm)]
    print(f"mode {target_mode:02x} fc {target} res0: oracle filt/direct dB:"," ".join(f"{10*np.log10(A[i]/Dd[i]):.0f}" for i in range(24,42)))
    print(f"                       sidra  filt/direct dB:"," ".join(f"{10*np.log10(B[i]/Dm[i]):.0f}" for i in range(24,42)))
