# The music of the film: every sound is worked out here, nothing is sampled.
# Times are those of film.js: 120 beats a minute, so a beat is half a second and a bar two. Few sounds, a hit under every word, and real silence.
import numpy as np, wave, json, time
SR=48000; SP=1.; L=73.; N=int(SR*L); rng=np.random.default_rng(11); T=2*np.pi; T0=time.time()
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
def wood_(n): t=tt(.16); f=hz(n); return (np.sin(T*f*t)+.4*np.sin(T*f*2.7*t)*np.exp(-t*60))*np.exp(-t*42)*np.clip(t/.001,0,1)
def glassy(n,d=3.): t=tt(d); f=hz(n); return sum(a*np.sin(T*f*k*t)*np.exp(-t*q) for k,a,q in((1,1,1.5),(2.005,.35,2.6),(4.02,.16,5),(6.6,.05,11)))*np.clip(t/.004,0,1)*np.clip((d-t)/.4,0,1)*.4
C=dict(Bm=(35,(59,62,66,69,74)),G=(31,(55,59,62,66,71)),D=(38,(57,62,66,69,74)),A=(33,(57,61,64,69,73)),Em=(28,(55,59,64,66,71)),Fm=(30,(57,61,64,66,73)))
hits=[]; S16=.125
def kick(t,g=1.): put('kick',K,t,g); hits.append((t,g))
def back2(t,g=1.,soft=False): put('drum',SNAP,t,.55*g,.12); put('drum',CL,t,(.16 if soft else .42)*g,-.05); (None if soft else put('drum',SN,t,.30*g))
def sub(n,t,d,g=.9,mid=.5): n=n if n>29 else n+12; put('sub',subbass(n,d),t,g); put('bass',midbass(n+12,d,mid),t,.40)
def boom(t,g=.5): q=tt(2.2); x=np.sin(T*np.cumsum(33+42*np.exp(-q*6))/SR)*np.exp(-q*2.4); put('fx',np.tanh(1.4*x)*np.clip(q/.004,0,1),t,g)
def crash(t0,g=.2): t=tt(3.2); x=band(rng.standard_normal((len(t),2)),2600,14000,2)*(np.exp(-t*2.1)*.7+np.exp(-t*14)*.5)[:,None]; put('drum',x,t0,g)
def rise(t0,t1,g=.10):
    n=int((t1-t0)*SR); u=np.arange(n)/n; x=sweep(rng.standard_normal((n,2)),400*30**u)*(u**2.4)[:,None]*np.clip((1-u)/.01,0,1)[:,None]; put('fx',x,t0,g)
def back(t,g=.2,d=1.3): u=tt(d)/d; x=band(rng.standard_normal((len(u),2)),1800,11000,2)*(u**5)[:,None]; put('fx',x,t-d,g)
# A word: everything at once, and then nothing
def word(t,c,top=None,g=1.,d=.22):
    root,ns=C[c]; kick(t,g); back2(t,.75*g); sub(root,t,d+.1,.95*g,1.3); put('saw',chord(tuple(ns)+(ns[1]+12,),d,'stab'),t,.95*g)
    for q in ns[1:]+((top,) if top else ()): put('pno',piano(q,.95,1.6),t,.40*g)
# The hook, two bars long; step, note
HOOK=[[(0,71),(3,74),(6,78),(8,76),(10,74),(12,71),(14,69)],[(0,71),(3,74),(6,81),(8,78),(11,76),(14,74)]]
def hook(t,bar,g=1.,up=0,a=0,b=16):
    for s,n in HOOK[bar%2]:
        if a<=s<b: u=t+s*S16; put('pno',piano(n+up,.85,1.8),u,.50*g); put('pno',piano(n-12+up,.6,1.4),u,.26*g); put('arp',pluck(n+up,.8),u,.24*g,.25 if s%4 else -.2)
# Two seconds of groove, or a part of it (steps a to b), at one of four strengths
def groove(t,c,k,a=0,b=16,fill=False):
    root,ns=C[c]; now=lambda s:a<=s<b; dur=(b-a)*S16; u0=t+a*S16
    if k>1: put('pad',chord(ns,dur,'pad'),u0,.5)
    for s,l,o in ((0,.62,0),(6,.28,0),(10,.42,0),(14,.2,12)):
        if now(s) and (k>1 or s!=14): sub(root+o,t+s*S16,min(l,(b-s)*S16),.9,[.3,.45,.8,1.4][k-1])
    for s,g in ([(0,1),(4,.9),(8,1),(12,.9)] if k>3 else [(0,1),(7,.6),(10,.9)] if k>1 else [(0,.8),(10,.6)]):
        if now(s) and not(fill and s>11): kick(t+s*S16,g)
    for s in (4,12):
        if now(s): back2(t+s*S16,1 if k>2 else .8,k<3)
    for s in range(a,b):
        u=t+s*S16; sw=.011*(s%2)
        put('hat',SH,u,[.5,.2,.34,.24][s%4]*[.16,.2,.24,.30][k-1],-.35,sw)
        if k>1 and s%4==2: put('hat',HH[s//4],u,.20 if k<4 else .34,.25,sw)
        if k>2 and s%4!=2: put('hat',HH[(s*7)%4],u,rng.uniform(.05,.11)*(1.5 if k>3 else 1),.3,sw)
        if s in(3,6,11): put('arp',wood_(78 if s!=6 else 83),u,.16,.5 if s!=6 else -.5,sw)
        if k>1 and s in(2,3,9,13): put('gtr',guitar(ns[(s*3)%5]+12),u,.20,-.4 if s%2 else .4,sw)
    if k>3:
        for s in (0,3,6,11,14):
            if now(s): put('saw',chord(tuple(ns)+(ns[1]+12,),.20,'stab'),t+s*S16,.85)
    if fill:
        for s in (12,13,14,15): tom(t+s*S16,(196,165,147,123)[s-12],.34)
def tom(t0,f,g): t=tt(.4); put('drum',np.tanh(1.6*np.sin(T*np.cumsum(f*(1+.7*np.exp(-t*24)))/SR))*np.exp(-t*9),t0,g,(f-150)/140)
# 0  A taskbar: one note in the dark
put('pad',chord((50,57,62),3.0,'pad'),.2,.30); put('pno',piano(66,.4,4.),.5,.62); put('pno',piano(54,.3,4.),.5,.34); put('pno',piano(64,.35,3.),1.5,.40)
put('drum',SNAP,2.5,.6); put('pno',piano(62,.5,3.),2.5,.62); put('pno',piano(50,.45,3.),2.5,.5); back(4,.26,1.0); rise(3,4,.08)
# 4  MyShell
boom(4,.6); crash(4,.20); kick(4); put('pad',chord(C['G'][1],1.95,'pad'),4,1.); sub(31,4,1.3,.8,.3); [put('pno',piano(n,.8,4.),4,.45) for n in(55,62,66,71)]
[put('pno',piano(n,.9,3.),4.5,.5) for n in(78,81,86)]; back2(4.5,.7); put('fx',glassy(98),4.5,.10); [put('drum',SNAP,5.5+i*.25,.35) for i in(0,1)]
groove(6,'Bm',2)
# 8  One. Pill.
word(8,'Bm',78); word(8.5,'D',81)
for i,(n,c) in enumerate(((71,'Bm'),(74,'Bm'),(78,'G'),(81,'G'),(83,'D'),(81,'D'),(78,'A'),(85,'A'))):   # a note for each thing the pill can be
    u=9+i*.5; put('pno',piano(n,.95,1.8),u,.62); put('pno',piano(n-12,.7,1.5),u,.34); put('arp',pluck(n,1.),u,.26); kick(u,.85); put('drum',SNAP,u+.25,.5,.12); put('drum',CL,u+.25,.14)
    if i%2==0: sub(C[c][0],u,.40,.9,.6); sub(C[c][0],u+.625,.2,.8,.6); put('pad',chord(C[c][1],1.,'pad'),u,.45)
    [put('hat',SH,u+j*S16,[.10,.04,.08,.05][j],-.35,.01*(j%2)) for j in range(4)]
# 13  Click it.
word(13,'Bm',78,1.,.16)
def click(t,g=.5): x=band(rng.standard_normal(1400),1200,7500,2)*np.exp(-tt(1400/SR)[:1400]*420); put('fx',x,t,g); put('fx',x[::-1][-500:]*.5,t+.075,g)
click(13.75,.55)
for i,c in enumerate(('Bm','G','D')): groove(14+2*i,c,3,fill=i==2); hook(14+2*i,i); 
crash(14,.12); boom(14,.3)
# 20  Answer right there.
word(20,'Bm',78); word(20.5,'A',81)
groove(20,'G',2,12); groove(22,'G',2); groove(24,'D',2,0,12); put('pad',chord(C['D'][1],1.4,'pad'),24,.3)
for i,n in enumerate((93,98)): put('fx',piano(n,1.,1.6),21.7+i*.09,.22)
word(25.5,'Bm',74,1.05,.2); boom(25.5,.45)
# 26.5  Ask it anything.
word(26.5,'G',79); word(27,'A',85); back(28,.14,.8)
groove(28,'Bm',2,0,12); word(29.5,'D',86,.95); groove(30,'G',2,4,12); word(31.5,'A',85,.95); groove(32,'Em',2,4); word(34,'D',90,1.); put('pad',chord(C['D'][1],1.45,'pad'),34,.7); sub(38,34.4,.9,.6,.2)
[put('drum',SN,33.5+i*.0625,.05+.03*i) for i in range(8)]
# 36  Every word, in time.
for i,(c,n) in enumerate((('Bm',74),('D',78),('Em',83),('A',88))): word(36+i*.5,c,n,.85+.07*i,.26); tom(36.25+i*.5,(147,165,196,220)[i],.4); tom(36.375+i*.5,(147,165,196,220)[i],.25)
back(38,.16,.6)
# 38  A song that does not exist
crash(38,.12); boom(38,.35)
for i,c in enumerate(('D','Bm','G')):
    root,ns=C[c]; u=38+2*i; put('pad',chord(ns,2,'pad'),u,1.); groove(u,c,2)
    for s in range(16): put('gtr',guitar(ns[(0,2,4,3,1,3,2,4)[s%8]]+12*(s%8==6),0),u+s*S16,.24*rng.uniform(.8,1.05),-.5 if s%2 else .4,.008*(s%2))
    [put('pno',piano(q,.5,2.4),u,.30,late=.012*j) for j,q in enumerate(ns)]
V=[(39.6,(78,78,81,78,76,74),1.15),(41,(76,78,81,83,81),1.15),(42.4,(81,81,83,81,78,76,78),1.05),(43.6,(74,76),.36)]
put('lead',line([(t-39.6+i*l/len(ns),n,l/len(ns)*(.95 if i<len(ns)-1 else 1.4)) for t,ns,l in V for i,n in enumerate(ns)],'voice',74),39.6,.46)
# 44.5  Glass: no drum at all
put('pad',chord((55,59,62,66,69),2.6,'pad'),44.5,1.); put('pad',chord((57,62,64,69,74),2.9,'pad'),47.,1.); put('sub',subbass(31,2.5),44.5,.6); put('sub',subbass(33,2.9),47.,.6); boom(44.5,.35)
for i,n in enumerate((86,90,93,98,97,93,90,88,86,90,95,98,93,90,88,86,81,86,90,93,98)): put('arp',glassy(n),44.5+i*.25,.30*(.7+.3*(i%3==0)),.7*np.sin(i*1.9))
for o,n in ((0,78),(1,81),(1.75,83),(2.5,81),(3.5,76),(4.25,78),(5,74)): put('pno',piano(n,.6,4.),44.5+o,.55)
# 50  Even here.
word(50,'Bm',78,1.,.24); boom(50,.4); groove(50,'Bm',2,8); groove(52,'A',3,0,12); hook(52,1,.8,0,0,12); rise(51.5,53.5,.10); [put('drum',SN,52.5+i*.0625,.03+.018*i) for i in range(16)]
# 54  Everything at once
crash(54,.24); boom(54,.55)
for i,c in enumerate(('Bm','G','D','A')):
    u=54+2*i; e=8 if i==3 else 16; groove(u,c,4,0,e); hook(u,i,1.05,0,0,e); hook(u,i,.45,12,0,e)
    put('lead',line([(s*S16,n,.17) for s,n in HOOK[i%2] if s<e],'saw',71),u,.36)
for i in range(4): put('drum',SN,60.5+i*S16,.15+.08*i)
# 61  Six things in three seconds
for i,(c,n) in enumerate((('Bm',74),('D',78),('G',79),('A',81),('Bm',83),('A',85))):
    u=61+i*.5; word(u,c,n,1.,.2); put('pno',piano(n+12,.95,1.4),u,.35)
    for s in range(4): put('hat',HH[s],u+s*S16,.30 if s%2 else .22,.25); put('hat',SH,u+s*S16,.12,-.35)
    kick(u+.25,.7); sub(C[c][0],u+.25,.2,.7,1.2)
[put('drum',SN,63.5+i*.0625,.08+.05*i) for i in range(6)]; back(64,.22,.9)
# 64  The name, and room to breathe
boom(64,.65); crash(64,.24); kick(64); put('pad',chord((50,57,62,66,69),4.2,'pad'),64,1.1); put('pad',chord((50,57,62,64,69),2.4,'pad'),68.2,.8); put('sub',subbass(38,2.4),64,.8); [put('pno',piano(n,.9,5.),64,.5) for n in(50,57,62,66,69,74)]
for t,n in ((66,78),(66.5,81),(67,86)): put('pno',piano(n,.7,4.),t,.62); put('pno',piano(n-12,.5,4.),t,.34); put('drum',SNAP,t,.30)
put('pno',piano(90,.5,4.),68,.40); put('fx',glassy(98),68,.08)
# ---------- What is seen is heard, softly and in key
def whoosh(t,d=.7,g=.05): n=int(d*SR); u=np.arange(n)/n; x=rng.standard_normal(n); y=sweep(x,500+3200*np.sin(np.pi*u)**2)*np.sin(np.pi*u)**2; put('fx',np.stack([y*(1-.6*u),y*(.4+.6*u)],1),t-d*.5,g)
def tick(t,g=.022): x=band(rng.standard_normal(2400),1600,5200,2)*np.exp(-tt(.05)*190); put('fx',x,t,g*(.7+.6*rng.random()),.15*rng.standard_normal())
whoosh(3.3,.8,.07);whoosh(25.35,.5,.10);whoosh(45.6,1.6,.03);whoosh(48.9,1.6,.03);whoosh(51.1,.8,.06);whoosh(57.6,.4,.06);whoosh(58.6,.35,.05);whoosh(59.6,.35,.05)
for t in (22.72,25.05): click(t,.30)
for i in range(21): tick(23.1+(i+1)/12.5,.05)
for t0,s,r in ((28.05,'18% of 2400',15),(30.55,'5 miles in km',20),(32.55,'how tall is the eiffel tower',29)):
    for i in range(len(s)): tick(t0+(i+1)/r,.045)
for i,n in enumerate((93,98)): put('fx',piano(n,1.,1.6),60+i*.09,.12)
print('played %.0f s'%(time.time()-T0))
# ---------- The mixing desk
tm=np.arange(N)/SR; film=tm*SP
auto=lambda P:np.interp(film,[a for a,_ in P],[b for _,b in P])
PLAN=[('open',0,4),('title',4,6),('walk',6,8),('pill',8,9),('words',9,13),('click',13,14),('full',14,20),('answer',20,21.5),('reply',21.5,25.5),('sent',25.5,26.5),('ask',26.5,28),('find',28,35.5),('every',36,38),('song',38,44),('glass',44.5,50),('even',50,51),('files',51,53.55),('deck',54,61),('more',61,63.9),('end',64,72)]
st['pad']=shape(shape(st['pad'],lo(3200,2)),hi(130,2)); st['saw']=shape(shape(st['saw'],lo(6000,2)),hi(170,2))
st['bass']=shape(st['bass'],hi(85,2)); st['pno']=shape(st['pno'],lambda f:hi(75,2)(f)*bell(320,-2.5)(f)*bell(4200,3,1)(f)); st['gtr']=shape(st['gtr'],hi(140,2)); st['arp']=shape(st['arp'],hi(260,2))
g=np.ones(N); n=int(.36*SR); e=np.arange(n)/SR; dip=np.clip(1-e/.26,0,1)**1.6*np.clip(e/.004,0,1)
for t,a in hits: i=int(t/SP*SR); m=min(n,N-i); g[i:i+m]=np.minimum(g[i:i+m],1-.72*a*dip[:m])
hole=np.ones(N)   # silence: the music stops, and with it nearly all of the room
for a,b in ((13.42,13.70),(13.86,14),(35.5,36),(44,44.5),(53.55,54),(63.9,64)): hole*=1-np.clip((film-a)/.05,0,1)*(film<b)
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
FEEL=dict(open=-23,title=-14,walk=-16,pill=-13,words=-14.5,click=-14.5,full=-13.2,answer=-13,reply=-16,sent=-14.5,ask=-13,find=-14.5,every=-12,song=-14.5,glass=-18.5,even=-13.5,files=-14.5,deck=-11.6,more=-11.4,end=-16.5); G=[]
# While the lens turns milky, the music sounds as if it came through it, and then it clears
haze=np.exp(auto([(46.8,np.log(16000)),(47.5,np.log(900)),(48.6,np.log(900)),(49.3,np.log(16000))])); a,b=int(44.5*SR),int(50*SR); X[a:b]=np.where((haze[a:b]<15000)[:,None],sweep(X[a:b],haze[a:b]),X[a:b])
for n,s_,e in PLAN: v=np.clip(FEEL[n]-lufs(X[int(s_*SR):int(e*SR)]),-14,14); G+=[(s_+.004 if s_ else 0,v),(e-.03,v)]; print(n,'%+.1f'%v,end=' ')
X*=10**(auto(G)/20)[:,None]
# The deep tones stay in the middle; the whole is held together, evened out and kept below the edge
low=shape(X,lo(130,2)); X=X-low+low.mean(1,keepdims=True)
def bands(x): 
    F=np.abs(np.fft.rfft(x.mean(1)))**2; f=np.fft.rfftfreq(len(x),1/SR); c=np.geomspace(40,14000,18); return c,np.array([10*np.log10(F[(f>=a/1.19)&(f<a*1.19)].sum()/len(x)+1e-12) for a in c])
c,b=bands(X[int(6*SR):int(64*SR)]); want=np.interp(np.log2(c),np.log2([40,60,110,250,1000,4000,14000]),[-3,0,-.5,-4,-7,-11,-18]); diff=want-b; diff-=np.median(diff); fix=np.clip(diff*.55,-5,5); fix=np.convolve(np.pad(fix,1,mode='edge'),[.25,.5,.25],'valid')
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
X*=(np.clip(tm/.15,0,1)*np.clip((71.9-tm)/2.6,0,1)**1.3)[:,None]; X=np.clip(X,-.89,.89)
# ---------- Measured, since it cannot be heard here
print('loudness %.1f LUFS, peak %.2f dB, held back at most %.1f dB'%(lufs(X),20*np.log10(np.abs(X).max()),-20*np.log10(p.min())))
cutout=lambda a,b,Y=X:Y[int(a/SP*SR):int(b/SP*SR)]
for n,s,e in PLAN:
    Y=cutout(s,e); F=np.abs(np.fft.rfft(Y.mean(1)))**2; f=np.fft.rfftfreq(len(Y),1/SR); m,d=Y.sum(1),Y[:,0]-Y[:,1]
    print(f'{n:5s} {lufs(Y):6.1f} LUFS  side {10*np.log10((d**2).mean()/(m**2).mean()):6.1f} dB ',' '.join(f'{100*F[(f>=a)&(f<b)].sum()/F.sum():5.1f}%' for a,b in((20,120),(120,400),(400,2000),(2000,6000),(6000,18000))),' loudest:',' '.join(f'{k}{20*np.log10(np.sqrt((cutout(s,e,v)**2).mean())+1e-6):.0f}' for k,v in level.items() if np.abs(cutout(s,e,v)).max()>1e-3))
n=int(72*SR); w=wave.open('music.wav','wb');w.setnchannels(2);w.setsampwidth(2);w.setframerate(SR);w.writeframes((X[:n]*32767+rng.random((n,2))-.5).astype('<i2').tobytes());w.close()
# How loud the drum and 24 parts of the music are, 60 times a second, for the light that dances to it
n=int(72*60)+1; m=X.mean(1); k_=level['kick'].mean(1); win=np.hanning(4096); ed=np.geomspace(50,9000,25); P=np.zeros((n,25)); fr=np.fft.rfftfreq(4096,1/SR)
for i in range(n):
    c=int(i/60*SR); a=np.zeros(4096); l0=max(0,c-2048); h0=min(len(m),c+2048); a[l0-c+2048:h0-c+2048]=m[l0:h0]; F=np.abs(np.fft.rfft(a*win))**2
    P[i,0]=(k_[max(0,c-400):c+800]**2).sum(); P[i,1:]=[F[(fr>=ed[j])&(fr<max(ed[j+1],ed[j]+12))].mean() for j in range(24)]
D=10*np.log10(P+1e-9); top=np.percentile(D,98,axis=0); V=np.clip((D-top+26)/26,0,1)**1.6; V[:,1:]=.25*np.roll(V[:,1:],1,1)+.5*V[:,1:]+.25*np.roll(V[:,1:],-1,1)
for i in range(1,n): V[i]=np.maximum(V[i],V[i-1]*.90)   # up at once, down softly
V=np.apply_along_axis(lambda a:np.convolve(np.pad(a,2,mode='edge'),[.1,.2,.4,.2,.1],'valid'),0,V)
json.dump([[round(float(x),3) for x in a] for a in V],open('beat.json','w')); print('done in %.0f s'%(time.time()-T0))
