import numpy as np,wave,zlib,struct,re
w=wave.open('music.wav');SR=48000;x=np.frombuffer(w.readframes(w.getnframes()),'<i2').reshape(-1,2)/32768;m=x.mean(1);SP=1.
print('seconds %.2f'%(len(x)/SR),'mean %.5f'%m.mean(),'at the edge',int((np.abs(x)>.889).sum()),'mono loses %.1f dB'%(10*np.log10((x**2).mean()/(m**2).mean())))
hf=np.abs(np.diff(m,3)); fr=hf[:len(hf)//480*480].reshape(-1,480); pk=fr.max(1); med=np.array([np.median(pk[max(0,i-60):i+60]) for i in range(len(pk))]); s=np.argsort(-(pk/(med+1e-4)))[:12]; print('sharpest moments (film time):',' '.join('%.2f(x%.0f)'%(i*.01*SP,pk[i]/(med[i]+1e-4)) for i in sorted(s)))
q=(np.abs(m)<2e-4); i=0; h=[]
while i<len(q):
    if q[i]:
        j=i
        while j<len(q) and q[j]: j+=1
        if j-i>SR*.04: h.append((round(i/SR*SP,2),round((j-i)/SR,2)))
        i=j
    i+=1
print('silences (film time, seconds):',h)
# do the notes that sound belong to the key of the piece (three sharps)?
names='C C# D D# E F F# G G# A A# B'.split(); odd=[]
for k in range(0,184):
    y=m[int(k*.5*SR):int((k+1)*.5*SR)]
    if len(y)<9000 or np.sqrt((y**2).mean())<.01: continue
    F=np.abs(np.fft.rfft(y*np.hanning(len(y)),1<<17))**2; f=np.fft.rfftfreq(1<<17,1/SR); o=(f>200)&(f<1300); pc=np.round(69+12*np.log2(f[o]/440)).astype(int)%12; e=np.bincount(pc,F[o],12); e/=e.sum(); out=[(names[z],round(100*e[z])) for z in range(12) if z not in {9,11,1,2,4,6,8} and e[z]>.07]
    if out: odd.append((k*.5,out))
print('notes outside the key, over 7%:',odd or 'none')
S=1200; step=len(m)//S; W=np.hanning(4096); ed=np.geomspace(30,18000,241); fq=np.fft.rfftfreq(4096,1/SR); I=np.zeros((300,S))
for i in range(S):
    y=m[i*step:i*step+4096]; y=np.pad(y,(0,4096-len(y))); F=np.abs(np.fft.rfft(y*W)); I[:240,i]=20*np.log10(np.interp(np.sqrt(ed[1:]*ed[:-1]),fq,F)[::-1]+1e-4); v=np.abs(x[i*step:(i+1)*step]).max(); I[299-int(v*58):300,i]=99
g=np.clip((I+25)/75,0,1); g[:240]*=1; rgb=np.stack([np.clip(g*2-.3,0,1),np.clip(g*1.6-.6,0,1)+.0,np.clip(.15+g*1.1-np.clip(g-.7,0,1)*2,0,1)],2); rgb=(np.repeat(rgb,2,0)*255).astype(np.uint8)
for t in (4,8,13,21,28,34,36,43,45,52,59,60,68,75,82): rgb[::4,int(t/92*S)]=255
raw=b''.join(b'\0'+r.tobytes() for r in rgb); ch=lambda t,d:struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d)); open('hear.png','wb').write(b'\x89PNG\r\n\x1a\n'+ch(b'IHDR',struct.pack('>IIBBBBB',S,600,8,2,0,0,0))+ch(b'IDAT',zlib.compress(raw))+ch(b'IEND',b''))
