# The music of the film: every sound is worked out here, nothing is sampled.
# Times are those of film.js (120 beats a minute, a bar is two seconds) and go by SP times faster, so it is 144, felt as a slow 72.
import numpy as np, wave, json, time
SR=48000; SP=1.2; L=122.6/SP; N=int(SR*L); rng=np.random.default_rng(11); T=2*np.pi; T0=time.time()
st={k:np.zeros((N,2)) for k in 'pad saw arp gtr pno lead sub bass kick drum hat fx'.split()}
hz=lambda n:440*2**((n-69)/12); tt=lambda d:np.arange(int(d*SR))/SR
def put(bus,x,t,g=1.,pan=0.,late=0.):
    i=int((t/SP+late)*SR)
    if i>=N or i<0: return
    if x.ndim==1: a=(pan+1)*np.pi/4; x=np.stack([x*np.cos(a),x*np.sin(a)],1)*1.3
    n=min(len(x),N-i); st[bus][i:i+n]+=x[:n]*g
def shape(x,H):
    n=2**int(np.ceil(np.log2(len(x)+1))); X=np.fft.rfft(x,n,axis=0); f=np.maximum(np.fft.rfftfreq(n,1/SR),1); h=H(f); return np.fft.irfft(X*(h if x.ndim==1 else h[:,None]),n,axis=0)[:len(x)]
lo=lambda c,o=4:lambda f:1/np.sqrt(1+(f/c)**(2*o)); hi=lambda c,o=4:lambda f:1/np.sqrt(1+(c/f)**(2*o))
band=lambda x,a,b,o=3:shape(x,lambda f:lo(b,o)(f)*hi(a,o)(f))
bell=lambda c,db,w=.7:lambda f:10**(db/20*np.exp(-(np.log2(f/c)/w)**2))
def sweep(x,cut,res=0.):   # a low-pass whose edge moves
    G=np.geomspace(150,16000,11); p=np.clip(np.log(cut/150)/np.log(16000/150)*10,0,9.999); k=p.astype(int); fr=p-k; y=np.zeros_like(x)
    for j,c in enumerate(G):
        w=np.where(k==j,1-fr,0)+np.where(k==j-1,fr,0)
        if w.max()>0: z=shape(x,lambda f:lo(c,2)(f)*(1+res*np.exp(-(np.log2(f/c)/.35)**2))); y+=z*(w if x.ndim==1 else w[:,None])
    return y
def saw(f,n,ph):   # without the harsh mirror tones of a plain one
    dt=np.broadcast_to(f/SR,(n,)); p=(ph+np.cumsum(dt))%1; y=2*p-1; a=p<dt; y[a]-=2*p[a]/dt[a]-(p[a]/dt[a])**2-1; b=p>1-dt; q=(p[b]-1)/dt[b]; y[b]-=q*q+2*q+1; return y
env=lambda t,d,a,r:np.clip(t/a,0,1)*np.clip((d+r-t)/r,0,1)
memo={}
def once(f):
    def g(*k):
        if (f.__name__,k) not in memo: memo[f.__name__,k]=f(*k)
        return memo[f.__name__,k]
    return g
# ---------- Instruments
@once
def piano(n,v=.6,d=3.2):   # a soft one, with felt between hammer and string
    t=tt(d); f=hz(n); o=np.zeros((len(t),2))
    for s,(c,p) in enumerate(((-.35,-.35),(.4,.35))):
        for h in range(1,17):
            F=f*2**(c/1200)*h*np.sqrt(1+.00035*h*h)
            if F>9000: break
            a=h**-.9*np.exp(-F/(900+2600*v))*(1-.75*(h%8==0)); k=.55+.32*(f/220)**.55*h**.75
            y=a*np.sin(T*F*t+rng.random()*.6)*(.75*np.exp(-t*k*2.4)+.25*np.exp(-t*k*.6)); o+=np.stack([y*(1-p*.6),y*(1+p*.6)],1)
    m=band(rng.standard_normal(len(t)),180,1400,2)*np.exp(-t*70)*.16; o+=m[:,None]; o*=(np.clip(t/.004,0,1)*np.clip((d-t)/.3,0,1))[:,None]; pan=np.clip((n-66)/40,-.5,.5); return o*np.array([1-pan,1+pan])*.42
@once
def guitar(n,mute=1):   # a string: a burst of noise that goes round and loses its brightness
    f=hz(n); P=int(SR/f-.5); d=1.1 if mute else 2.4; m=int(d*SR); x=shape(np.random.default_rng(n).standard_normal(P*4),lo(3800,1))[:P]; x-=x.mean(); x-=.6*np.roll(x,P//5); y=np.zeros(m+P+2); y[:P]=x; loss=.984 if mute else .996
    i=P
    while i<m: j=min(i+P-1,m); y[i:j]=loss*(.5*y[i-P:j-P]+.5*y[i-P-1:j-P-1]) if i>P else loss*y[i-P:j-P]; i=j
    r=f*(P+.5)/SR; z=np.interp(np.arange(m)*r,np.arange(m),y[:m]); t=tt(d)[:len(z)]; z=shape(z,lambda q:hi(90,2)(q)*bell(210,4)(q)*bell(2600,3)(q)*lo(7500,2)(q)); return z/np.abs(z).max()*np.clip((d-t)/.2,0,1)
@once
def pluck(n,b=1.):
    d=.75; t=tt(d); x=sum(saw(hz(n+c),len(t),rng.random()) for c in(-.07,.06,12.02)); y=sweep(x,300+b*5200*np.exp(-t*17)+500*b*np.exp(-t*4),.7); return y*np.exp(-t*5.5)*np.clip(t/.002,0,1)*.4
@once
def chord(ns,d,kind):
    r=1.1 if kind=='pad' else .10; t=tt(d+r); o=np.zeros((len(t),2)); V=[(-.11,-.9),(-.05,.5),(0,-.1),(.06,-.5),(.12,.9)]
    for n in ns:
        for c,p in V: y=saw(hz(n+c)*(1+.0006*np.sin(T*(.3+rng.random()*.4)*t+rng.random()*6)),len(t),rng.random()); a=(p+1)*np.pi/4; o[:,0]+=y*np.cos(a); o[:,1]+=y*np.sin(a)
    e=env(t,d,.45,r)**1.3 if kind=='pad' else env(t,d,.004,r)*(.45+.55*np.exp(-t*7)); return o*e[:,None]/len(ns)*.33
def line(notes,kind,start):   # a tune in one breath; the pitch slides from note to note
    end=max(o+d for o,n,d in notes); t=tt((end+1.2)/SP); f=np.zeros(len(t)); a=np.zeros(len(t))
    for k,(o,n,d) in enumerate(notes):
        i=int(o/SP*SR); f[i:]=n; u=t[i:]-o/SP; D=d/SP; e=np.clip(u/(.012 if kind=='saw' else .05),0,1)*np.where(u<D,.72+.28*np.exp(-u*6),0); 
        rel=np.where(u>=D,.72*np.exp(-(u-D)*13),0); a[i:]=np.maximum(e+rel,a[i:]*np.exp(-u*22))
    k=int(.018*SR); f=np.convolve(np.pad(f,(k,0),mode='edge'),np.ones(k)/k,'valid')[:len(t)]; since=np.zeros(len(t))
    for o,n,d in notes: i=int(o/SP*SR); since[i:]=t[i:]-o/SP
    F=hz(f+.13*np.sin(T*5.3*t)*np.clip((since-.22)/.3,0,1))
    if kind=='saw':
        o=np.zeros((len(t),2))
        for c,p in((-.10,-.7),(-.04,.3),(.05,-.3),(.11,.7)):
            y=saw(F*2**(c/12),len(t),rng.random()); q=(p+1)*np.pi/4; o+=np.stack([y*np.cos(q),y*np.sin(q)],1)
        o=shape(o*.22,lambda q:lo(4600,2)(q)*hi(220,2)(q)); s=np.sin(T*np.cumsum(F)/SR); return (o+.30*s[:,None])*a[:,None]
    p=T*np.cumsum(F)/SR; y=np.sin(p)+.34*np.sin(2*p)+.20*np.sin(3*p)+.07*np.sin(4*p)+.05*np.sin(5*p); y+=band(rng.standard_normal(len(t)),1500,5200,2)*.10; return y*a*.62
@once
def subbass(n,d): t=tt(d+.06); f=hz(n)*(1+.5*np.exp(-t*60)); p=T*np.cumsum(f)/SR; return np.tanh(1.3*np.sin(p)+.12*np.sin(2*p))*env(t,d,.006,.05)*(.8+.2*np.exp(-t*5))
@once
def midbass(n,d,b): t=tt(d+.08); x=saw(hz(n),len(t),.1)+saw(hz(n+.09),len(t),.6)+.7*saw(hz(n+12-.06),len(t),.3); y=sweep(x,160+b*(1500*np.exp(-t*9)+520),.5); return np.tanh(y*1.1)*env(t,d,.004,.06)*.5
def kick_(): t=tt(.5); f=46.2+190*np.exp(-t*42)+38*np.exp(-t*12); x=np.sin(T*np.cumsum(f)/SR)*np.exp(-t*7.2)*np.clip((.5-t)/.1,0,1); return np.tanh(2.1*x)*.9+band(rng.standard_normal(len(t)),1800,7500,2)*np.exp(-t*240)*.5
def snare_(): t=tt(.6); w=rng.standard_normal((len(t),2)); b=(np.sin(T*185*t-3*np.exp(-t*70))+.45*np.sin(T*370*t))*np.exp(-t*24); z=band(w,1300,9500,2)*(np.exp(-t*19)+.22*np.exp(-t*6.5))[:,None]; return np.tanh(1.5*(.75*b[:,None]+.62*z))*np.clip((.6-t)/.1,0,1)[:,None]
def clap_(): t=tt(.45); z=band(rng.standard_normal((len(t),2)),850,6500,2); e=sum(np.where(t>=k,np.exp(-(t-k)*r),0)*g for k,r,g in((0,230,.8),(.011,230,.8),(.023,230,.9),(.034,20,.85))); return z*e[:,None]*.75
def snap_(): t=tt(.2); return band(rng.standard_normal(len(t)),1500,5200,3)*(np.exp(-t*85)+.6*np.where(t>.008,np.exp(-(t-.008)*55),0))+.25*np.sin(T*1950*t)*np.exp(-t*110)
def metal(d,k): t=tt(d); x=sum(np.sign(np.sin(T*r*418*t+i)) for i,r in enumerate((1,1.342,1.231,1.653,1.952,2.152)))/6; return shape(.55*x+.65*rng.standard_normal(len(t)),lambda f:hi(7600,4)(f)*lo(15000,2)(f))*np.exp(-t*k)*np.clip((d-t)/.02,0,1)
K,SN,CL,SNAP=kick_(),snare_(),clap_(),snap_(); HH=[metal(.09,70+8*i) for i in range(4)]; OH=metal(.42,11)
t=tt(.11); SH=band(rng.standard_normal(len(t)),4200,12000,2)*np.sin(np.pi*np.minimum(t/.11,1))**1.6
def crash(t0,g=.2): t=tt(3.2); x=band(rng.standard_normal((len(t),2)),2600,14000,2)*(np.exp(-t*2.1)*.7+np.exp(-t*14)*.5)[:,None]; put('drum',x,t0,g)
def tom(t0,f,g): t=tt(.4); put('drum',np.tanh(1.6*np.sin(T*np.cumsum(f*(1+.7*np.exp(-t*24)))/SR))*np.exp(-t*9),t0,g,(f-130)/140)
# ---------- What is played
C=dict(G=(31,(55,59,62,66,69)),A=(33,(57,61,64,69,71)),Bm=(35,(57,59,62,66,73)),Fm=(30,(57,61,64,66,69)),DF=(30,(57,62,64,66,69)),D=(38,(57,62,64,66,69)),Em=(28,(55,59,62,64,66)),As=(33,(57,62,64,69,71)),AC=(37,(57,61,64,69,71)),Bb=(34,(58,62,65,69,74)),C=(36,(60,64,67,72,74)))
PLAN=[('open',0,'G A Bm As'),('walk',8,'G A Bm DF As'),('full',18,'G A Bm Fm G A'),('home',30,'Bm G D A Em G A'),('soft',44,'Em Bm G DF Em As'),('find',56,'G A Bm Fm G Em A'),('song',70,'D AC Bm G A'),('wide',80,'G DF Em Bm G Em As'),('drop',94,'G A Bm Fm G DF A'),('top',108,'Bm G Bb/C'),('end',114,'D G D D')]
BARS=[(n,s+2*i,i,len(p.split()),c) for n,s,p in PLAN for i,c in enumerate(p.split())]
# The tune, bar by bar, over the chords it was written for: beat, note, beats
HOOK=[[(0,78,1.5),(1.5,81,1.5),(3,83,1)],[(0,81,1.5),(1.5,76,2.5)],[(0,74,1.5),(1.5,78,1.5),(3,81,1)],[(0,81,1),(1,78,1),(2,76,1),(3,73,1)],[(0,78,1.5),(1.5,81,1.5),(3,83,1)],[(0,86,1.5),(1.5,81,2.4)],[(0,76,1.5),(1.5,81,1.5),(3,85,1)]]
TOP=[[(0,86,1.5),(1.5,85,1.5),(3,81,1)],[(0,83,1.5),(1.5,81,1.5),(3,78,1)],[(0,86,2),(2,88,1.9)]]
SONG=[[(0,74,1),(1,76,1),(2,78,1.8)],[(0,81,1.5),(1.5,78,.5),(2,76,1.8)],[(0,74,1),(1,73,1),(2,74,1.8)],[(0,69,2.4),(2.5,71,.5),(3,74,1)],[(0,76,2.5),(2.5,73,1.3)]]
tune=lambda B,a=0,b=99,up=0:[(i*2+o*.5,n+up,d*.5) for i,bar in enumerate(B[a:b]) for o,n,d in bar]
hum=lambda s=.004:abs(rng.standard_normal())*s
KICKS=dict(walk=[(0,1),(10,.8)],full=[(0,1),(6,.7),(10,.9)],home=[(0,1),(7,.65),(10,.9)],find=[(0,1),(6,.7),(10,.9)],song=[(0,.9),(10,.7)],drop=[(0,1),(3,.7),(6,.8),(10,1)],top=[(0,1),(4,1),(8,1),(12,1)])
hits=[]
for sec,t,i,n,c in BARS:
    last=i==n-1; parts=[(c,0,2)] if '/' not in c else [(c.split('/')[0],0,1),(c.split('/')[1],1,1)]
    big=sec in('drop','top'); beat=sec in KICKS
    for name,off,dur in parts:
        root,ns=C[name]; u=t+off; d=dur/SP
        # strings underneath, always
        if not(sec=='end' and i>2): put('pad',chord(ns,d if not(sec=='end' and i==2) else d*2.2,'pad'),u,dict(open=.75,soft=.62,wide=1.0,song=.7,end=.95,drop=.62,top=.65).get(sec,.55))
        # bass
        if sec in('walk','full','home','find','song','drop','top'):
            R={'walk':[(0,1.15),(1.25,.6)],'full':[(0,.65),(.75,.4),(1.25,.65)],'home':[(0,.8),(.875,.3),(1.25,.65)],'find':[(0,.65),(.75,.4),(1.25,.65)],'song':[(0,1.2),(1.25,.65)],'drop':[(0,.33),(.375,.33),(.75,.42),(1.25,.65)],'top':[(k*.5+.25,.22) for k in range(4)]+[(k*.5,.2) for k in range(4)]}[sec]
            for o,l in R:
                if o<dur: put('sub',subbass(root if root>29 else root+12,l/SP),u+o,.9); put('bass',midbass(root+12,l/SP,dict(walk=.35,song=.3,home=.6,drop=1.5,top=1.3).get(sec,.7)),u+o,.55 if big else .42)
        elif sec in('soft','wide','end') and not(sec=='wide' and last): put('sub',subbass(root if root>29 else root+12,d*(.96 if sec!='end' else 1)),u,.55)
        # wide saws in the lift
        if big:
            for s in ([0,3,6,10,12] if sec=='drop' else range(2,16,4) if dur==2 else (2,6)): 
                if s*.125<dur: put('saw',chord(tuple(ns)+(ns[1]+12,),(.30 if s in(0,6,12) else .2)/SP,'stab'),u+s*.125,.95 if s in(0,6,10) else .75)
        # piano
        if sec in('soft','end','open','song'):
            g=dict(open=.55,soft=.8,song=.5,end=.75)[sec]; put('pno',piano(root+12 if root<37 else root,.45),u,g*.8)
            for j,q in enumerate(ns if sec!='song' else ns[1:4]): put('pno',piano(q,.42),u,g*.52,late=.012*j+hum())
        elif sec in('walk','home','find'):
            for s,g in ((3,.36),(6,.26),(11,.32)): 
                for j,q in enumerate(ns[1:4]): put('pno',piano(q,.5,1.6),u+s*.125,g,late=.004*j+hum())
        # guitar: one string after another
        G={'walk':[0,2,3,4,2,3,1,3],'home':[0,2,4,3,1,3,4,2],'soft':[0,None,2,None,4,None,3,None],'song':[0,2,3,4,3,2,4,3],'full':[0,3,None,4,2,None,3,4],'find':[0,3,None,4,2,None,3,4],'wide':[4,None,None,3,None,None,2,None]}.get(sec)
        if G and not(sec=='wide' and i<1):
            for s,a in enumerate(G):
                if a is not None: put('gtr',guitar(ns[a]+(12 if s%4==3 else 0),0 if sec in('soft','wide') else 1),u+s*.25,(.30 if s%4 else .38)*rng.uniform(.8,1.05),-.45 if s%2 else .35,hum(.005)+.006*(s%2))
        # quick bright notes that answer
        if sec in('full','find','drop','top','home'):
            for s in range(int(8*dur)):
                if sec=='home' and s%4!=2: continue
                if s%16 in(0,3,6,7,9,12,14): put('arp',pluck(ns[(s*3+i)%5]+12+(12 if s%5==4 else 0),dict(full=.45,find=.6,home=.4,drop=.9,top=1.).get(sec)),u+s*.125,(.17 if big else .20)*rng.uniform(.75,1.05),.6*np.sin(s*2.4))
    if beat:
        gap=sec!='top' and last
        for s,g in KICKS[sec]:
            if not(gap and s>=12): put('kick',K,t+s*.125,g*(.98 if big else .85)); hits.append((t+s*.125,g*(1 if big else .7)))
        for s in ((8,) if sec!='top' else (4,12)):
            if sec in('song','walk') : put('drum',SNAP,t+s*.125,.55,.08); put('drum',CL,t+s*.125,.12)
            else: put('drum',SN,t+s*.125,.62 if big else .46); put('drum',CL,t+s*.125,.36 if big else .22)
        if sec in('full','home','find','drop') and i%2: put('drum',SN,t+15*.125,.10); put('drum',SN,t+5*.125,.06)
        for s in range(16):
            v=[.9,.18,.5,.24,.75,.18,.55,.34][s%8]*rng.uniform(.8,1.1); sw=.009*(s%2)
            if s%2==0 or big or(sec in('full','find') and s%8 in(3,7)): put('hat',HH[int(rng.integers(4))],t+s*.125,v*(.40 if big else .27 if sec!='song' else .16),.22,sw+hum(.002))
            if sec!='walk' or i>1: put('hat',SH,t+s*.125,[.5,.2,.32,.24][s%4]*(.30 if big else .22),-.35,sw)
        for s in ((14,) if sec!='top' else (2,6,10,14)):
            if sec not in('song','walk'): put('hat',OH,t+s*.125,.30 if big else .17,-.15)
        if gap and sec in('full','home','find','walk'):
            for s,f in ((12,210),(13,170),(14,140),(15,112)): tom(t+s*.125,f,.30)
        if gap and sec=='drop':
            for s in range(8,16): put('drum',SN,t+s*.125,.12+.05*(s-8))
    if sec=='soft' : put('drum',SNAP,t+1,.40,.1); [put('hat',SH,t+s*.25,.10+.05*(s%2),-.3) for s in range(8)]
    if sec=='wide' and i in(3,4,5): put('kick',K,t,.42); hits.append((t,.5)); put('kick',K,t+.375,.24)
# The tune comes back again and again, each time on something else
for o,n,d in [(0,78,1.5),(1.5,81,1.5),(3,83,1),(4,81,1.5),(5.5,76,2.5),(8,74,1.5),(9.5,78,1.5),(11,81,1),(12,76,3)]: put('pno',piano(n,.62),o*.5+.02,.85); put('pno',piano(n-12,.4),o*.5+.02,.30)
for o,n,d in tune(HOOK,0,4): put('pno',piano(n,.7,2.4),22+o-4,.42); put('arp',pluck(n,.7),18+o,.22)
for o,n,d in tune(HOOK,4,5)+[(2,76,.75),(2.75,81,1.2)]: put('arp',pluck(n,.7),26+o,.22); put('pno',piano(n,.7,2.4),26+o,.42)
for o,n,d in [(0,78,1),(1.5,74,.5),(2,71,1.5),(4,78,1),(5.5,76,.5),(6,73,1.5),(8,71,1),(9.5,74,.5),(10,78,1.4),(12,76,1.5)]: put('pno',piano(n+12,.6,2.6),30+o,.34)
for o,n,d in [(0,79,1),(1,78,1),(2,74,1.5),(4,74,.75),(4.75,78,.75),(6,81,1.5),(8,79,1),(9,78,1),(10,76,1.8)]: put('pno',piano(n,.62),44+o,.72)
for o,n,d in tune(HOOK,0,5): put('pno',piano(n,.7,2.4),56+o,.40); put('arp',pluck(n,.8),56+o,.20)
put('lead',line(tune(SONG),'voice',70),70,.42)
for o,n,d in tune(SONG): put('pno',piano(n,.55),70+o,.30)
for o,n,d in [(0,86,2),(2,81,2),(4,83,2),(6,78,2),(8,86,1.5),(9.5,83,.5),(10,88,2)]: put('pno',piano(n,.6,4.),80.05+o,.46)
H=tune(HOOK)+[(14+o,n,d) for o,n,d in tune(TOP)]
put('lead',line(H,'saw',94),94,.40); put('lead',line([(o,n-12,d) for o,n,d in H],'saw',94),94,.17)
for o,n,d in H: put('pno',piano(n,.9,2.),94+o,.30)
for o,n,g in [(0,90,.7),(0,78,.6),(.75,81,.45),(1.5,83,.5),(2,81,.6),(2.75,78,.45),(4,74,.75),(4.02,81,.4),(4.04,86,.5)]: put('pno',piano(n,.6,4.),114+o,g)
# ---------- From scene to scene
def rise(t0,t1,g=.10):
    n=int((t1-t0)/SP*SR); u=np.arange(n)/n; x=sweep(rng.standard_normal((n,2)),400*30**u)*(u**2.4)[:,None]*np.clip((1-u)/.01,0,1)[:,None]; put('fx',x,t0,g)
def back(t,g=.2,d=1.3): u=tt(d)/d; x=band(rng.standard_normal((len(u),2)),1800,11000,2)*(u**5)[:,None]; put('fx',x,t-d*SP,g)
def boom(t,g=.5): q=tt(2.2); x=np.sin(T*np.cumsum(33+42*np.exp(-q*6))/SR)*np.exp(-q*2.4); put('fx',np.tanh(1.4*x)*np.clip(q/.004,0,1),t,g)
for t,g in ((8,.42),(18,.30),(30,.36),(44,.36),(56,.33),(70,.30),(80,.45),(94,.6),(108,.45),(114,.5)): boom(t,g)
for t,g in ((8,.10),(18,.14),(30,.14),(56,.12),(94,.26),(108,.22),(114,.24)): crash(t,g)
for t in (8,18,30,44,56,70,80,108,114): back(t,.13)
rise(4.6,8,.09);rise(27,30,.05);rise(88,93.6,.16);rise(111,114,.10);back(93.9,.24,1.8)
for s in range(16): put('drum',SN,92+s*.1,.03+.018*s)   # a roll, and then nothing at all for a moment before the lift
# ---------- What is seen is heard, softly and in key
def whoosh(t,d=.7,g=.05): n=int(d*SR); u=np.arange(n)/n; x=rng.standard_normal(n); y=sweep(x,500+3200*np.sin(np.pi*u)**2)*np.sin(np.pi*u)**2; put('fx',np.stack([y*(1-.6*u),y*(.4+.6*u)],1),t-d*.5*SP,g)
@once
def drop(n): q=tt(.3); f=hz(n)*(1+.22*(1-np.exp(-q*30))-.22); return np.sin(T*np.cumsum(f)/SR)*np.exp(-q*20)*np.clip(q/.003,0,1)
def pop(t,n=74,g=.07,pan=0): put('fx',drop(n),t,g,pan)
def tick(t,g=.022): x=band(rng.standard_normal(2400),1600,5200,2)*np.exp(-tt(.05)*190); put('fx',x,t,g*(.7+.6*rng.random()),.15*rng.standard_normal())
whoosh(3.0,.8,.05);whoosh(4.6,1.6,.035);pop(7.35,62,.14)
for i,n in enumerate((74,78,81,86,83,90)): pop(1.05+i*.24,n,.045,(-1)**i*.6)
for i in range(5): pop(8.2+i*.13,(69,74,76,78,81)[i],.035,-.2*i)
for i,(t,n) in enumerate(((20.5,74),(22,76),(23,78),(24,81),(25,78),(26,76),(27,78),(28.2,74))): pop(t,n,.075)
for t in (30.5,33.5,35.5,37.5,39.5,41.5,43.6,49.2,53.1,58.35,66.75,70.8,73.2,79.4): pop(t,66,.06)
for t in (45.5,105.3): [put('fx',piano(n,1.,1.6),t+i*.09,.20 if t<50 else .13) for i,n in enumerate((93,98))]
for t in (49.15,53.05): tick(t,.06);tick(t+.07,.035)
for i in range(21): tick(50+i/11)
for t0,s,r in ((58.4,'18% of 2400',13),(61.4,'5 miles in km',13),(64.6,'how tall is the eiffel tower',16)):
    for i in range(len(s)): tick(t0+(i+1)/r)
for t0 in (59.32,62.45,66.8):
    for i in range(9): tick(t0+.05+.85*(i/9)**1.5,.020)
    put('fx',piano(90,.9,2.),t0+.75,.16)
whoosh(87.95,.8,.045)
for i in range(9): pop(80.9+i*.72,(86,81,90,78,93)[i%5],.030,(-1)**i*.6)
for t in (96,97.2,98.4,99.6,100.6,101.9,103.2,104.4): whoosh(t,.35,.05)
for i in range(16): pop(114.3+i*.05,(74,78,81,86)[i%4]+(12 if i>7 else 0),.028,(-1)**i*.7)
whoosh(116.5,1.3,.03); print('played %.0f s'%(time.time()-T0))
# ---------- The mixing desk
tm=np.arange(N)/SR; film=tm*SP
auto=lambda P:np.interp(film,[a for a,_ in P],[b for _,b in P])
cut=np.exp(auto([(a,np.log(b)) for a,b in ((0,380),(7,2200),(8,1100),(18,1500),(29,2300),(30,1500),(43,2200),(44,800),(55,1500),(56,1300),(69,2300),(70,1300),(79,1800),(80,600),(88,1500),(93.4,8000),(94,3600),(108,4200),(113.8,9000),(114,3200),(121,500))]))
st['pad']=shape(sweep(st['pad'],cut,.25),hi(130,2)); st['saw']=shape(sweep(st['saw'],np.exp(auto([(94,np.log(3000)),(102,np.log(5200)),(108,np.log(5200)),(114,np.log(9500))])),.2),hi(170,2))
st['bass']=shape(st['bass'],hi(85,2)); st['pno']=shape(st['pno'],lambda f:hi(75,2)(f)*bell(320,-2.5)(f)*bell(4200,3,1)(f)); st['gtr']=shape(st['gtr'],hi(140,2)); st['arp']=shape(st['arp'],hi(260,2))
g=np.ones(N); n=int(.36*SR); e=np.arange(n)/SR; dip=np.clip(1-e/.26,0,1)**1.6*np.clip(e/.004,0,1)
for t,a in hits: i=int(t/SP*SR); m=min(n,N-i); g[i:i+m]=np.minimum(g[i:i+m],1-.72*a*dip[:m])
hole=1-np.clip((film-93.55)/.06,0,1)*(film<94)   # the moment of silence
D={'pad':(1.05,.0,.30,0),'saw':(2.7,.0,.16,.06),'arp':(1.7,0,.30,.50),'gtr':(1.4,.20,.22,.25),'pno':(.44,.12,.34,.14),'lead':(1.2,0,.28,.26),'sub':(.32,0,0,0),'bass':(.80,0,0,0),'kick':(.62,.03,0,0),'drum':(1.55,.22,.06,0),'hat':(1.35,.08,0,0),'fx':(.8,0,.35,.15)}
DU={'pad':1,'saw':1,'arp':.7,'gtr':.35,'bass':.8,'sub':.9,'lead':.25,'pno':.2}
dry=np.zeros((N,2)); room=np.zeros((N,2)); hall=np.zeros((N,2)); echo=np.zeros((N,2)); level={}
for k,(v,r,h,d) in D.items():
    x=st[k]*v*hole[:,None]
    if k in DU: x=x*(1-DU[k]*(1-g))[:,None]
    level[k]=x; dry+=x; room+=x*r; hall+=x*h; echo+=x*d
s=int(.375/SP*SR); ec=np.zeros((N,2)); src=shape(echo.mean(1),lambda f:hi(350,2)(f)*lo(4200,1)(f))
for k in range(1,7): ec[k*s:,k%2]+=src[:N-k*s]*.62*.55**(k-1); ec[k*s:,1-k%2]+=src[:N-k*s]*.16*.55**(k-1)
hall+=ec*.35
def verb(x,d,dark,pre):   # the high tones die away first, as in a real room
    t=tt(d*1.25); ir=np.zeros((len(t),2)); E=[120,300,700,1500,3200,6500,12000]
    for a,b,q in zip(E,E[1:],(1.,1.05,.95,.8,.6,.35)): ir+=band(rng.standard_normal((len(t),2)),a,b,2)*np.exp(-t*6.9/(d*q))[:,None]*(b/a)**-.5*(dark if a>2500 else 1)
    ir*=np.clip(t/.012,0,1)[:,None]; ir/=np.sqrt((ir**2).sum(0)); p=int(pre*SR); M=2**int(np.ceil(np.log2(N+len(t)))); y=np.fft.irfft(np.fft.rfft(x,M,axis=0)*np.fft.rfft(ir,M,axis=0),M,axis=0)[:N]; return np.concatenate([np.zeros((p,2)),y[:N-p]])
X=dry+ec*.8+verb(room,.55,.9,.004)*.75+verb(hall,3.0,.7,.024)*.62*(1-.45*(1-g))[:,None]*(.12+.88*hole)[:,None]
# Every scene as loud as it should feel: quiet at first, a rest in the middle, the lift near the end
KW=lambda f:hi(60,1)(f)*(1+.58/(1+(1500/f)**4))
def lufs(x): y=shape(x,KW); h=int(.4*SR); p=np.array([(y[i:i+h]**2).mean(0).sum() for i in range(0,max(1,len(y)-h),h//4)])+1e-12; l=-.691+10*np.log10(p); a=p[l>-70]; r=-.691+10*np.log10(a.mean())-10; return -.691+10*np.log10(p[l>max(r,-70)].mean())
FEEL=dict(open=-20.5,walk=-16.5,full=-14.8,home=-15,soft=-18,find=-14.8,song=-15.5,wide=-18.5,drop=-12.2,top=-11.6,end=-16.5); G=[]
for n,s_,q in PLAN: e=s_+2*len(q.split()); v=np.clip(FEEL[n]-lufs(X[int(s_/SP*SR):int(min(e,121)/SP*SR)]),-14,14); G+=[(s_+.02 if s_ else 0,v),(e-.05,v)]; print(n,'%+.1f'%v,end=' ')
X*=10**(auto(G)/20)[:,None]
# The deep tones stay in the middle; the whole is held together, evened out and kept below the edge
low=shape(X,lo(130,2)); X=X-low+low.mean(1,keepdims=True)
def bands(x): 
    F=np.abs(np.fft.rfft(x.mean(1)))**2; f=np.fft.rfftfreq(len(x),1/SR); c=np.geomspace(40,14000,18); return c,np.array([10*np.log10(F[(f>=a/1.19)&(f<a*1.19)].sum()/len(x)+1e-12) for a in c])
c,b=bands(X[int(18/SP*SR):int(114/SP*SR)]); want=np.interp(np.log2(c),np.log2([40,60,110,250,1000,4000,14000]),[-3,0,-.5,-4,-7,-11,-18]); diff=want-b; diff-=np.median(diff); fix=np.clip(diff*.55,-5,5); fix=np.convolve(np.pad(fix,1,mode='edge'),[.25,.5,.25],'valid')
X=shape(X,lambda f:10**(np.interp(np.log2(f),np.log2(c),fix)/20)*hi(28,3)(f)*lo(18500,4)(f)); print('evened out, dB:',' '.join(f'{int(a)}:{q:+.1f}' for a,q in zip(c,fix)))
def smooth(p,a,r):   # rises within a, falls within r (in steps of 1 ms)
    y=np.zeros_like(p); v=p[0]
    for i,q in enumerate(p): v+=(q-v)*(a if q>v else r); y[i]=v
    return y
B=SR//1000; nb=N//B+1; ms=lambda x:np.abs(np.pad(x,((0,nb*B-N),(0,0)))).reshape(nb,-1)
X*=10**((-15.5-lufs(X))/20)
r=20*np.log10(np.sqrt(smooth((ms(X)**2).mean(1),.06,.008))+1e-6); G=-np.clip(r+14,0,99)*.30; X*=np.interp(np.arange(N),np.arange(nb)*B,10**(G/20))[:,None]
X*=10**((-14-lufs(X))/20); X=np.where(np.abs(X)>.6,np.sign(X)*(.6+.4*np.tanh((np.abs(X)-.6)/.4)),X)
p=np.minimum(1,.84/np.maximum(ms(X).max(1),1e-6)); p=np.min([np.roll(p,k) for k in range(-4,5)],0); p=1-smooth(1-p,.7,.012); p=np.minimum(p,np.minimum(1,.84/np.maximum(ms(X).max(1),1e-6))); X*=np.interp(np.arange(N),np.arange(nb)*B,p)[:,None]
X*=(np.clip(tm/.15,0,1)*np.clip((121.4/SP-tm)/2.0,0,1)**1.3)[:,None]; X=np.clip(X,-.89,.89)
# ---------- Measured, since it cannot be heard here
print('loudness %.1f LUFS, peak %.2f dB, held back at most %.1f dB'%(lufs(X),20*np.log10(np.abs(X).max()),-20*np.log10(p.min())))
cutout=lambda a,b,Y=X:Y[int(a/SP*SR):int(b/SP*SR)]
for n,s,q in PLAN: 
    e=min(s+2*len(q.split()),121.4); Y=cutout(s,e); F=np.abs(np.fft.rfft(Y.mean(1)))**2; f=np.fft.rfftfreq(len(Y),1/SR); m,d=Y.sum(1),Y[:,0]-Y[:,1]
    print(f'{n:5s} {lufs(Y):6.1f} LUFS  side {10*np.log10((d**2).mean()/(m**2).mean()):6.1f} dB ',' '.join(f'{100*F[(f>=a)&(f<b)].sum()/F.sum():5.1f}%' for a,b in((20,120),(120,400),(400,2000),(2000,6000),(6000,18000))),' loudest:',' '.join(f'{k}{20*np.log10(np.sqrt((cutout(s,e,v)**2).mean())+1e-6):.0f}' for k,v in level.items() if np.abs(cutout(s,e,v)).max()>1e-3))
n=int(121.5/SP*SR); w=wave.open('music.wav','wb');w.setnchannels(2);w.setsampwidth(2);w.setframerate(SR);w.writeframes((X[:n]*32767+rng.random((n,2))-.5).astype('<i2').tobytes());w.close()
# How loud the drum and 24 parts of the music are, 60 times a second, for the light that dances to it
n=int(121.5/SP*60)+1; m=X.mean(1); k_=level['kick'].mean(1); win=np.hanning(4096); ed=np.geomspace(50,9000,25); P=np.zeros((n,25)); fr=np.fft.rfftfreq(4096,1/SR)
for i in range(n):
    c=int(i/60*SR); a=np.zeros(4096); l0=max(0,c-2048); h0=min(len(m),c+2048); a[l0-c+2048:h0-c+2048]=m[l0:h0]; F=np.abs(np.fft.rfft(a*win))**2
    P[i,0]=(k_[max(0,c-400):c+800]**2).sum(); P[i,1:]=[F[(fr>=ed[j])&(fr<max(ed[j+1],ed[j]+12))].mean() for j in range(24)]
D=10*np.log10(P+1e-9); top=np.percentile(D,98,axis=0); V=np.clip((D-top+26)/26,0,1)**1.6; V[:,1:]=.25*np.roll(V[:,1:],1,1)+.5*V[:,1:]+.25*np.roll(V[:,1:],-1,1)
for i in range(1,n): V[i]=np.maximum(V[i],V[i-1]*.90)   # up at once, down softly
V=np.apply_along_axis(lambda a:np.convolve(np.pad(a,2,mode='edge'),[.1,.2,.4,.2,.1],'valid'),0,V)
json.dump([[round(float(x),3) for x in a] for a in V],open('beat.json','w')); print('done in %.0f s'%(time.time()-T0))
