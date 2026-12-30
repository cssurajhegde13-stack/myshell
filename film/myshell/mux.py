# mux.py out.mp4 sound(0/1) seg...   puts the pieces of the film and its music into one file that starts playing at once
import sys,json,struct,base64
out,snd,segs=sys.argv[1],sys.argv[2]!='0',sys.argv[3:]
u32=lambda *a:struct.pack('>%dI'%len(a),*a)
def box(t,*p): b=b''.join(p); return u32(len(b)+8)+t.encode()+b
def full(t,v,f,*p): return box(t,u32(v<<24|f),*p)
M=[json.load(open(s+'.json')) for s in segs]; W,H=M[0]['w'],M[0]['h']; assert len({m['desc'] for m in M})==1,'the pieces differ'
vs=[x for m in M for x in m['sizes']]; vk=[i+1 for i,k in enumerate(k for m in M for k in m['keys']) if k]; vd=b''.join(open(s+'.h264','rb').read() for s in segs); assert sum(vs)==len(vd)
nv=len(vs); TS=60000; FD=1000; dur=nv*1000//60
A=json.load(open('music.json')) if snd else None; ad=open('music.aac','rb').read() if snd else b''; as_=A['sizes'] if snd else []
# second by second, sound next to its pictures
chunks=[];vi=ai=vo=ao=0
while vi<nv:
    n=min(30,nv-vi); s=sum(vs[vi:vi+n]); chunks.append(('v',vd[vo:vo+s],n)); vi+=n; vo+=s
    if snd:
        k=0;s=0
        while ai<len(as_) and (ai*1024/48000)<(vi/60) or (vi>=nv and ai<len(as_)): s+=as_[ai]; ai+=1; k+=1
        if k: chunks.append(('a',ad[ao:ao+s],k)); ao+=s
MAT=u32(0x10000,0,0,0,0x10000,0,0,0,0x40000000)
def stbl(entry,stts,sizes,kind,base,sync=None):
    off=[];p=base;per=[]
    for c in chunks:
        if c[0]==kind: off.append(p); per.append(c[2])
        p+=len(c[1])
    sc=[(i+1,n) for i,n in enumerate(per) if i==0 or n!=per[i-1]]
    return box('stbl',full('stsd',0,0,u32(1),entry),full('stts',0,0,u32(1,*stts)),*([full('stss',0,0,u32(len(sync),*sync))] if sync else []),full('stsc',0,0,u32(len(sc),*[x for i,n in sc for x in(i,n,1)])),full('stsz',0,0,u32(0,len(sizes),*sizes)),full('stco',0,0,u32(len(off),*off)))
def trak(id,ts,d,hdlr,head,st,w,h,vol):
    return box('trak',full('tkhd',0,3,u32(0,0,id,0,dur,0,0),struct.pack('>HHHH',0,0,vol,0),MAT,u32(w<<16,h<<16)),box('mdia',full('mdhd',0,0,u32(0,0,ts,d),struct.pack('>HH',0x55c4,0)),full('hdlr',0,0,u32(0),hdlr,u32(0,0,0),b'\0'),box('minf',head,box('dinf',full('dref',0,0,u32(1),full('url ',0,1))),st)))
def moov(base):
    e=box('avc1',b'\0'*6,struct.pack('>H',1),b'\0'*16,struct.pack('>HH',W,H),u32(0x480000,0x480000,0),struct.pack('>H',1),b'\0'*32,struct.pack('>Hh',24,-1),box('avcC',base64.b64decode(M[0]['desc'])),box('colr',b'nclx',struct.pack('>HHHB',1,1,1,0)))
    t=[trak(1,TS,nv*FD,b'vide',full('vmhd',0,1,b'\0'*8),stbl(e,(nv,FD),vs,'v',base,vk),W,H,0)]
    if snd:
        d=base64.b64decode(A['desc']); D=lambda t,b:bytes([t,0x80,0x80,0x80,len(b)])+b
        es=D(3,struct.pack('>HB',2,0)+D(4,bytes([0x40,0x15,0,0,0])+u32(256000,192000)+D(5,d))+D(6,b'\2'))
        a=box('mp4a',b'\0'*6,struct.pack('>H',1),b'\0'*8,struct.pack('>HHHH',2,16,0,0),u32(48000<<16),full('esds',0,0,es))
        t.append(trak(2,48000,len(as_)*1024,b'soun',full('smhd',0,0,u32(0)),stbl(a,(len(as_),1024),as_,'a',base),0,0,0x100))
    return box('moov',full('mvhd',0,0,u32(0,0,1000,dur,0x10000),struct.pack('>HH',0x100,0),u32(0,0),MAT,b'\0'*24,u32(3)),*t)
f=box('ftyp',b'isom',u32(512),b'isomiso2avc1mp41'); n=len(f)+len(moov(0))+8; m=moov(n)
open(out,'wb').write(f+m+u32(8+sum(len(c[1]) for c in chunks))+b'mdat'+b''.join(c[1] for c in chunks)); print(out,nv/60,'s',round((n+len(vd)+len(ad))/1e6,1),'MB')
