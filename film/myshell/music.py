# The music of the film: every sound is worked out here, nothing is sampled.
# Times are those of film.js and times.json: 120 beats a minute, so a beat is half a second and a bar two. It gets loud and quiet with the pictures.
# Keys and clicks have a mixing channel of their own, and the music steps back a little for them, so they are always clear.
import numpy as np, wave, json, time
SR=48000; SP=1.; L=93.; END=92; TM=json.load(open('times.json')); N=int(SR*L); rng=np.random.default_rng(11); T=2*np.pi; T0=time.time()
st={k:np.zeros((N,2)) for k in 'pad saw arp gtr pno lead sub bass kick drum hat fx sfx'.split()}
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
C=dict(A=(33,(57,61,64,69,73)),E=(28,(56,59,64,68,71)),Fm=(30,(57,61,66,69,73)),D=(38,(57,62,66,69,74)),Bm=(35,(59,62,66,71,74)),Cm=(37,(56,61,64,68,73)))
hits=[]; S16=.125
def kick(t,g=1.): put('kick',K,t,g); hits.append((t,g))
def back2(t,g=1.,soft=False): put('drum',SNAP,t,.55*g,.12); put('drum',CL,t,(.16 if soft else .42)*g,-.05); (None if soft else put('drum',SN,t,.30*g))
def sub(n,t,d,g=.9,mid=.5): n=n if n>29 else n+12; put('sub',subbass(n,d),t,g); put('bass',midbass(n+12,d,mid),t,.40)
def boom(t,g=.5): q=tt(2.2); x=np.sin(T*np.cumsum(33+42*np.exp(-q*6))/SR)*np.exp(-q*2.4); put('fx',np.tanh(1.4*x)*np.clip(q/.004,0,1),t,g)
def rise(t0,t1,g=.10):
    n=int((t1-t0)*SR); u=np.arange(n)/n; x=sweep(rng.standard_normal((n,2)),400*30**u)*(u**2.4)[:,None]*np.clip((1-u)/.01,0,1)[:,None]; put('fx',x,t0,g)
def back(t,g=.2,d=1.3): u=tt(d)/d; x=band(rng.standard_normal((len(u),2)),1800,11000,2)*(u**5)[:,None]; put('fx',x,t-d,g)
# A word: everything at once, and then nothing
def word(t,c,top=None,g=1.,d=.22):
    root,ns=C[c]; kick(t,g); back2(t,.75*g); sub(root,t,d+.1,.95*g,1.3); put('saw',chord(tuple(ns)+(ns[1]+12,),d,'stab'),t,.95*g)
    for q in ns[1:]+((top,) if top else ()): put('pno',piano(q,.95,1.6),t,.40*g)
# The hook, two bars long; step, note
HOOK=[[(0,73),(3,76),(6,81),(8,80),(10,76),(12,73),(14,71)],[(0,73),(3,76),(6,83),(8,81),(11,80),(14,76)]]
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
def bells(t,ns,step=.0625,g=.2): [put('arp',glassy(n),t+i*step,g*(1-.04*i),.6*np.sin(i*1.7)) for i,n in enumerate(ns)]
def roll(a,b,g=.05,n=None): n=n or int(round((b-a)*16)); [put('drum',SN,a+i*(b-a)/n,g*(.3+1.5*i/n)) for i in range(n)]
def shake(a,b,g=.1): [put('hat',SH,a+i*S16,g*[1,.45,.75,.5][i%4],-.35,.01*(i%2)) for i in range(int(round((b-a)/S16)))]
def low(c,t,d,g=.8,mid=.4): sub(C[c][0],t,d,g,mid)
# 0  Somebody types a sentence in the dark: the keys are the music, and one chord waits behind them
put('pad',chord((57,64,69),3.3,'pad'),.1,.32); [put('pno',piano(n,.4,4.),t,g) for t,n,g in((.5,73,.42),(.5,57,.30),(1.5,76,.36),(2.5,80,.40),(2.5,64,.26))]; put('drum',SNAP,3.,.22); rise(3.52,4.,.16); back(4,.20,.45)
# 4  Colour runs over the screen, the name falls into place
boom(4,.6); crash(4,.20); kick(4); put('pad',chord((57,62,66,69,76),1.95,'pad'),4,1.); low('D',4,1.3,.8,.3); [put('pno',piano(n,.85,4.),4,.42) for n in(50,57,62,66,69,74)]
bells(4.35,(81,85,88,93),.07,.26); [put('pno',piano(n,.95,3.),4.75,.46) for n in(76,81,85)]; back2(4.75,.6); shake(5,6,.10); groove(6,'E',2); bells(6,(80,83,88),.125,.14)
# 8  Built on Smooth: warm, and slower
crash(8,.08); boom(8,.3)
for t,c,d in((8,'Fm',1.),(9,'D',1.),(10,'A',.95)): put('pad',chord(C[c][1],d,'pad'),t,.9); low(c,t,d*.9,.7,.2); [put('pno',piano(n,.65,3.),t,.34,late=.02*i) for i,n in enumerate(C[c][1])]
for t,n in((8.25,81),(8.75,80),(9,78),(9.5,76),(10,78),(10.25,81),(10.5,85)): put('pno',piano(n,.75,3.),t,.5)
for t in(8.5,9.5,10.5): put('drum',SNAP,t,.42)
shake(9,11,.09); kick(10,.7); kick(10.25,.8); rise(10.2,11,.08); roll(10.5,11,.06,6)
# 11  One bar. One pill.
word(11,'D',81,.9); shake(11,13,.14); kick(11.5,.7); [put('gtr',guitar(n),11.25+i*.125,.26,-.4+.8*(i%2)) for i,n in enumerate((74,78,81,78,74))]
word(12,'E',83,.95); kick(12.5,.7); [put('gtr',guitar(n),12.25+i*.125,.26,-.4+.8*(i%2)) for i,n in enumerate((76,80,83,80))]; roll(12.5,13,.08); back(13,.22,.6)
# 13  Eight things a pill can be: a step higher with each
crash(13,.18); boom(13,.35)
for i,c in enumerate(('A','E','Fm')): groove(13+2*i,c,3,fill=i==2)
for i,(a,b) in enumerate(((73,81),(76,83),(76,80),(78,83),(80,85),(81,85),(83,88),(85,90))):
    u=13+i*.75; [put('pno',piano(n,.95,1.8),u+j*S16*2,.5) for j,n in enumerate((a,b,a+12 if a+12<94 else b))]; put('arp',pluck(a,1.),u,.30,-.3); put('arp',pluck(b,1.),u+.25,.24,.3); put('arp',pluck(b,.6),u+.5,.14)
# 19  Click. Home.
word(19,'D',81,1.,.14); boom(19.5,.45); crash(19.5,.12); put('pad',chord(C['D'][1]+(76,),1.4,'pad'),19.5,.9); low('D',19.5,1.2,.8,.5); bells(19.55,(69,74,76,78,81,86),.05,.18); shake(20,21,.12); kick(20,.8); back2(20.25,.6); kick(20.625,.7); roll(20.5,21,.07); rise(20,21,.08)
# 21  Seven tools, one a second
HOOKS=((73,76,81),(71,76,80),(73,78,81),(74,78,81),(76,81,85),(76,80,83),(78,81,86))
crash(21,.16)
for i,c in enumerate(('A','E','Fm','D','A','E','D')):
    u=21+i; root,ns=C[c]; kick(u); kick(u+.625,.7); back2(u+.5,.9); low(c,u,.34,.9,.9); low(c,u+.375,.18,.8,.7); low(c,u+.625,.25,.85,.9); put('saw',chord(tuple(ns)+(ns[1]+12,),.14,'stab'),u,.72); put('saw',chord(tuple(ns)+(ns[1]+12,),.10,'stab'),u+.375,.5); put('pad',chord(ns,1.,'pad'),u,.35); shake(u,u+1,.22)
    [put('hat',HH[j],u+.125+j*.25,.20,.25) for j in range(4)]; [put('pno',piano(n,.95,1.6),u+q*S16,.5) for q,n in zip((0,3,6),HOOKS[i])]; put('arp',pluck(HOOKS[i][0],1.),u,.24)
# 28  A message. Answered.
word(28,'Fm',78,1.,.2); word(28.8,'D',81,1.,.2); back(29.25,.10,.3)
# 29.25  The reply: soft, or the keys could not be heard
put('pad',chord(C['D'][1],1.75,'pad'),29.25,.7); put('pad',chord(C['A'][1],2.,'pad'),31,.65); put('pad',chord(C['E'][1],.9,'pad'),33.,.6); low('D',29.3,1.2,.55,.1); low('A',31,1.4,.55,.1); low('E',33,.7,.6,.2)
bells(29.6,(88,93),.09,.34); [put('gtr',guitar(n,0),29.5+i*.25,.16,.5*(-1)**i) for i,n in enumerate((69,74,78,74,69,74,73,69,64,69,73,69,64,68))]; [put('drum',SNAP,t,.26) for t in(30,31,32,33)]; [kick(t,.45) for t in(29.5,30.5,31.5,32.5)]
rise(33.24,34,.13); [put('arp',pluck(n,.9),33.25+i*.0625,.16+.01*i,-.8+.15*i) for i,n in enumerate((69,71,73,76,78,81,83,85,88,90,93))]
# 34  Sent.
crash(34,.2); boom(34,.4); word(34,'A',85,1.,.3); put('pad',chord(C['A'][1],.95,'pad'),34,.6); bells(34,(81,85,88,93,97,100),.06,.24); kick(34.5,.8); back2(34.5,.7); shake(34,35,.16); roll(34.75,35,.08,4)
# 35  Ask it anything.
word(35,'Fm',78,.95); word(35.25,'E',83,.95); low('D',35.5,.3,.8); back(36,.12,.4)
# 36  A question, and its answer lands on the beat
for a,z,c,k,top in((36,37.4,'D','Fm',85),(38.25,39.6,'E','A',85),(40.2,42.35,'Fm','D',86)):
    put('pad',chord(C[c][1],z-a,'pad'),a,.5); n=int((z-a)/.25)
    for i in range(n): put('gtr',guitar(C[c][1][(0,2,4,3)[i%4]]+12),a+i*.25,.20,.4*(-1)**i)
    [kick(a+i*.5,.55) for i in range(int((z-a)/.5+.2))]; low(c,a,.4,.7,.2); low(c,a+.75,.3,.7,.2); shake(a,z-.15,.09); back(z,.17,.35)
    crash(z,.13); boom(z,.4); word(z,k,top,1.05,.3); put('pad',chord(C[k][1],.75,'pad'),z,.7); bells(z,[top-12,top-9 if top!=86 else top-8,top-5,top],.07,.24)
kick(38.,.7); back2(37.9,.4); back2(40,.4); kick(42.85,.8)
# 43  Every word, in time.
for i,(c,n) in enumerate((('Fm',78),('D',81),('A',85),('E',88))): word(43+i*.5,c,n,.9+.06*i,.26); tom(43.25+i*.5,(165,196,220,247)[i],.36); tom(43.375+i*.5,(165,196,220,247)[i],.24); shake(43+i*.5,43.5+i*.5,.16)
back(45,.18,.5)
# 45  A song that does not exist, sung by nobody
crash(45,.13); boom(45,.4)
for i,c in enumerate(('A','E','Fm','D')):
    root,ns=C[c]; u=45+2*i; e=16 if i<3 else 8; put('pad',chord(ns,e*S16,'pad'),u,.9); groove(u,c,2,0,e)
    for q in range(e): put('gtr',guitar(ns[(0,2,4,3,1,3,2,4)[q%8]]+12*(q%8==6),0),u+q*S16,.22*rng.uniform(.8,1.05),-.5 if q%2 else .4,.008*(q%2))
    [put('pno',piano(q,.5,2.4),u,.28,late=.012*j) for j,q in enumerate(ns)]
SING=[(46.6,(76,81,80,76,78,80)),(48.1,(80,83,81,80,78)),(49.6,(78,81,85,83,81,80,78)),(51.1,(81,80,78,76,74,73))]
put('lead',line([(t-46.6+i*1.2/len(ns),n,1.2/len(ns)*(.95 if i<len(ns)-1 else 1.15)) for t,ns in SING for i,n in enumerate(ns)],'voice',76),46.6,.46)
# 52  Glass: no drums at all, and air
boom(52,.3)
for t,ns,r,d in((52,(57,62,66,69,73),38,2.4),(54.25,(56,61,64,68,71),37,2.4),(56.5,(54,59,62,69,73),35,2.4)): put('pad',chord(ns,d,'pad'),t,1.); put('sub',subbass(r,d),t,.55)
for i,n in enumerate((85,90,93,97,93,90,85,88,92,95,92,88,85,83,86,90,93,97,93,90,86,90,85,81,86,90,93)): put('arp',glassy(n),52+i*.25,.28*(.7+.3*(i%3==0)),.7*np.sin(i*1.9))
for o,n in((.0,81),(1.25,85),(2.25,80),(3.25,76),(4.5,78),(5.25,81),(6,76)): put('pno',piano(n,.55,4.),52+o,.50)
back(59,.14,.9)
# 59  And now, everywhere.
word(59,'D',81,1.,.18); word(59.5,'E',83,1.05,.24); roll(59.5,60,.10); back(60,.2,.4)
# 60  Windows itself
crash(60,.2); boom(60,.4)
for i,(c,e) in enumerate((('A',16),('E',16),('Fm',16))): groove(60+2*i,c,3,0,e); hook(60+2*i,i,.75,0,0,e)
put('pad',chord(C['D'][1],1.3,'pad'),66,.9); low('D',66,.6,.8,.5); kick(66); [put('pno',piano(n,.95,2.),t,.55) for t,n in((66,78),(66.35,81),(66.62,83),(66.88,86))]; shake(66,67.2,.16); kick(66.5,.8); rise(66.2,67.25,.10); roll(66.75,67.25,.08); word(67.25,'D',86,1.05,.12)
# 68  Windows fly, one to every beat
crash(68,.22); boom(68,.5)
for i,(c,e) in enumerate((('Fm',16),('D',12),('A',16),('E',12))):
    u=(68,70,71.5,73.5)[i]; groove(u,c,4,0,e); hook(u,i,1.,0,0,e)
for i,n in enumerate((78,81,85,88,90,88)): t=(68.02,68.5,69,69.5,70,70.5)[i]; put('arp',pluck(n,1.),t,.36,-.6+.24*i)
for t,c,n in((71.5,'A',85),(72.5,'A',88),(73.5,'E',88)): word(t,c,n,.8,.25)
roll(74.5,75,.12); rise(74,75,.09)
# 75  Everything at once
crash(75,.24); boom(75,.55)
for i,(c,e) in enumerate((('A',16),('E',16),('Fm',16),('D',8))):
    u=75+2*i; groove(u,c,4,0,e); hook(u,i,1.,0,0,e); hook(u,i,.42,12,0,e); put('lead',line([(q*S16,n,.17) for q,n in HOOK[i%2] if q<e],'saw',73),u,.30)
for i,n in enumerate((69,71,73,76,78,81,83,85,88,90,93,95,97,100,102)): put('arp',pluck(n,1.),75+i*.25,.20,.8*np.sin(i*2.1))
roll(81.25,82,.14); rise(80.6,82,.12); back(82,.22,.8)
# 82  The name again, a thank-you, and room to breathe
boom(82,.65); crash(82,.24); kick(82); put('pad',chord((50,57,62,66,69,76),4.1,'pad'),82,1.05); put('pad',chord((49,56,61,64,69),2.,'pad'),86,.8); put('pad',chord((45,57,61,64,69),3.,'pad'),88,.8); put('sub',subbass(38,3.4),82,.75); put('sub',subbass(37,1.8),86,.5); put('sub',subbass(33,2.6),88,.55); [put('pno',piano(n,.9,5.),82,.46) for n in(50,57,62,66,69,74)]; bells(82.05,(81,85,88,93),.07,.24)
for t,n in((84,78),(84.5,81),(85,85),(86,83),(86.5,80),(87.5,76),(88,81)): put('pno',piano(n,.65,4.),t,.56); put('pno',piano(n-12,.45,4.),t,.30)
[put('drum',SNAP,t,.24) for t in(84,84.5,85)]; bells(88,(88,93,97),.12,.16)
# ---------- Keys and clicks: soft, round, and close to the ear
Q=np.random.default_rng(3)
def key(t,g=1.,f=1.,big=0.):   # the finger lands, the key meets the bottom, and a little later it comes up again
    d=.34; x=tt(d); f=f*Q.uniform(.985,1.015); g=g*Q.uniform(.86,1.06); w=lambda:Q.standard_normal(len(x))
    a=np.clip(x/.0012,0,1); y=band(w(),900,3500,2)*np.exp(-x*210)*1.05+band(w(),3500,8200,2)*np.exp(-x*520)*.42
    y+=sum(q*np.sin(T*h*f*x+Q.random())*np.exp(-x*k) for h,q,k in((220,.62,46-14*big),(440,.40,72),(880,.20,118),(1320,.07,170)))*a
    s=np.clip(x-.006,0,None); y+=(x>.006)*np.sin(T*(110-18*big)*f*s)*np.exp(-s*(34-13*big))*(.55+.35*big)*np.clip(s/.003,0,1)
    u=.082+Q.uniform(-.012,.014)+.05*big; z=np.clip(x-u,0,None); y+=(x>u)*(band(w(),1400,4600,2)*np.exp(-z*300)*.34+.13*np.sin(T*610*f*z)*np.exp(-z*120))
    put('sfx',y*np.clip((d-x)/.03,0,1),t,g,Q.uniform(-.28,.28))
def mouse(t,g=1.,f=1.):
    d=.24; x=tt(d); w=lambda:Q.standard_normal(len(x)); a=np.clip(x/.0008,0,1); y=band(w(),1500,6500,2)*np.exp(-x*430)*.85+(np.sin(T*1320*f*x)*np.exp(-x*260)*.34+np.sin(T*660*f*x)*np.exp(-x*150)*.40+np.sin(T*220*f*x)*np.exp(-x*75)*.42)*a
    z=np.clip(x-.088,0,None); y+=(x>.088)*(band(w(),1900,7000,2)*np.exp(-z*520)*.40+np.sin(T*1820*f*z)*np.exp(-z*300)*.17+np.sin(T*780*f*z)*np.exp(-z*180)*.14); put('sfx',y,t,g,.06)
def air(t,d=.5,g=.05,way=1): n=int(d*SR); u=np.arange(n)/n; y=sweep(Q.standard_normal(n),700+4200*np.sin(np.pi*u)**2)*np.sin(np.pi*u)**2; p=u if way>0 else 1-u; put('sfx',np.stack([y*np.cos(p*np.pi/2),y*np.sin(p*np.pi/2)],1),t-d*.5,g)
for n,o in TM['type'].items():
    for c,t in zip(o['s'],o['t']): key(t,{'open':1.0,'reply':1.35}.get(n,1.15)*(1.08 if c==' ' else 1),.75 if c==' ' else (1,1,1.125,1,.89)[(ord(c)*7)%5],.35 if c==' ' else 0)
for t in TM['enter']: key(t,1.7,.70,1.)
for t in TM['click']: mouse(t,2.1 if 60<t else 1.6)
for t in TM['right']: mouse(t,2.4,.86)
for t in TM['tab']: key(t,2.0,.75,.4)
for i in range(1,7): air(21+i,.42,.10,(-1)**i)
for t,d,g in((11.1,.6,.06),(33.6,.8,.13),(48.6,.7,.06),(53.4,1.2,.04),(56,1.2,.04),(66.15,.6,.09),(71.55,.4,.08),(72.5,.3,.06),(73.5,.3,.06),(82,.7,.08)): air(t,d,g)
for a in(37.4,39.6,42.35): [put('sfx',shape(np.sin(T*2100*tt(.03))*np.exp(-tt(.03)*260),hi(400,2)),a+.05+j*.034,.10*(1-j/16),-.4+.05*j) for j in range(14)]
print('played %.0f s'%(time.time()-T0))
# ---------- The mixing desk
tm=np.arange(N)/SR; film=tm*SP
auto=lambda P:np.interp(film,[a for a,_ in P],[b for _,b in P])
PLAN=[('open',0,4),('title',4,8),('built',8,11),('bar',11,13),('pill',13,19),('home',19,21),('tools',21,28),('message',28,29.25),('reply',29.25,34),('sent',34,35),('ask',35,36),('find',36,43),('every',43,45),('song',45,52),('glass',52,59),('now',59,60),('files',60,67.4),('deck',68,75),('all',75,82),('end',82,91)]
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
FEEL=dict(open=-25,title=-13.5,built=-17,bar=-14.5,pill=-13,home=-15,tools=-12.3,message=-13.5,reply=-19,sent=-13,ask=-13.5,find=-15.5,every=-12.3,song=-13.8,glass=-20.5,now=-13,files=-13.8,deck=-11.6,all=-11,end=-17); G=[]
# While the lens turns milky, the music sounds as if it came through it, and then it clears
haze=np.exp(auto([(53.1,np.log(16000)),(53.9,np.log(1300)),(55.6,np.log(1300)),(56.5,np.log(16000))])); a,b=int(52*SR),int(59*SR); X[a:b]=np.where((haze[a:b]<15000)[:,None],sweep(X[a:b],haze[a:b]),X[a:b])
for n,s_,e in PLAN: v=np.clip(FEEL[n]-lufs(X[int(s_*SR):int(e*SR)]),-14,14); G+=[(s_+.004 if s_ else 0,v),(e-.03,v)]; print(n,'%+.1f'%v,end=' ')
X*=10**(auto(G)/20)[:,None]
# The deep tones stay in the middle; the whole is held together, evened out and kept below the edge
low=shape(X,lo(130,2)); X=X-low+low.mean(1,keepdims=True)
def bands(x): 
    F=np.abs(np.fft.rfft(x.mean(1)))**2; f=np.fft.rfftfreq(len(x),1/SR); c=np.geomspace(40,14000,18); return c,np.array([10*np.log10(F[(f>=a/1.19)&(f<a*1.19)].sum()/len(x)+1e-12) for a in c])
c,b=bands(X[int(6*SR):int(82*SR)]); want=np.interp(np.log2(c),np.log2([40,60,110,250,1000,4000,14000]),[-3,-1.2,-2.4,-6,-7,-8,-12]); diff=want-b; diff-=np.median(diff); fix=np.clip(diff*.75,-6,6); fix=np.convolve(np.pad(fix,1,mode='edge'),[.25,.5,.25],'valid')
X=shape(X,lambda f:10**(np.interp(np.log2(f),np.log2(c),fix)/20)*hi(28,3)(f)*lo(18500,4)(f)); print('evened out, dB:',' '.join(f'{int(a)}:{q:+.1f}' for a,q in zip(c,fix)))
def smooth(p,a,r):   # rises within a, falls within r (in steps of 1 ms)
    y=np.zeros_like(p); v=p[0]
    for i,q in enumerate(p): v+=(q-v)*(a if q>v else r); y[i]=v
    return y
B=SR//1000; nb=N//B+1; ms=lambda x:np.abs(np.pad(x,((0,nb*B-N),(0,0)))).reshape(nb,-1)
X*=10**((-15.5-lufs(X))/20)
r=20*np.log10(np.sqrt(smooth((ms(X)**2).mean(1),.06,.008))+1e-6); G=-np.clip(r+14,0,99)*.30; X*=np.interp(np.arange(N),np.arange(nb)*B,10**(G/20))[:,None]
X*=10**((-14-lufs(X))/20)
# Now the keys and clicks: louder where the music is, and the music makes a little room for each
q=shape(st['sfx'],lambda f:hi(75,2)(f)*lo(12000,2)(f)); size=10**(auto([p for n,s_,e in PLAN for p in((s_,max(0,FEEL[n]+19)*.55),(e-.01,max(0,FEEL[n]+19)*.55))])/20); near=verb(q,.30,.8,.003)*.10
SFX=(q+near)*size[:,None]*.40; w_=np.sqrt(smooth((ms(SFX)**2).mean(1),.6,.018)); duck=1-.42*np.clip(w_/.035,0,1); MUS=X.copy(); X=X*np.interp(np.arange(N),np.arange(nb)*B,duck)[:,None]; level['sfx']=SFX; X+=SFX
X=np.where(np.abs(X)>.6,np.sign(X)*(.6+.4*np.tanh((np.abs(X)-.6)/.4)),X)
p=np.minimum(1,.84/np.maximum(ms(X).max(1),1e-6)); p=np.min([np.roll(p,k) for k in range(-4,5)],0); p=1-smooth(1-p,.7,.012); p=np.minimum(p,np.minimum(1,.84/np.maximum(ms(X).max(1),1e-6))); X*=np.interp(np.arange(N),np.arange(nb)*B,p)[:,None]
X*=(np.clip(tm/.15,0,1)*np.clip((91.9-tm)/2.8,0,1)**1.3)[:,None]; X=np.clip(X,-.89,.89)
# ---------- Measured, since it cannot be heard here
print('loudness %.1f LUFS, peak %.2f dB, held back at most %.1f dB'%(lufs(X),20*np.log10(np.abs(X).max()),-20*np.log10(p.min())))
cutout=lambda a,b,Y=X:Y[int(a/SP*SR):int(b/SP*SR)]
for n,s,e in PLAN:
    Y=cutout(s,e); F=np.abs(np.fft.rfft(Y.mean(1)))**2; f=np.fft.rfftfreq(len(Y),1/SR); m,d=Y.sum(1),Y[:,0]-Y[:,1]
    print(f'{n:5s} {lufs(Y):6.1f} LUFS  side {10*np.log10((d**2).mean()/(m**2).mean()):6.1f} dB ',' '.join(f'{100*F[(f>=a)&(f<b)].sum()/F.sum():5.1f}%' for a,b in((20,120),(120,400),(400,2000),(2000,6000),(6000,18000))),' loudest:',' '.join(f'{k}{20*np.log10(np.sqrt((cutout(s,e,v)**2).mean())+1e-6):.0f}' for k,v in level.items() if np.abs(cutout(s,e,v)).max()>1e-3))
n=int(END*SR); w=wave.open('music.wav','wb');w.setnchannels(2);w.setsampwidth(2);w.setframerate(SR);w.writeframes((X[:n]*32767+rng.random((n,2))-.5).astype('<i2').tobytes());w.close()
# How loud the drum and 24 parts of the music are, 60 times a second, for the light that dances to it
n=int(END*60)+1; m=X.mean(1); k_=level['kick'].mean(1); win=np.hanning(4096); ed=np.geomspace(50,9000,25); P=np.zeros((n,25)); fr=np.fft.rfftfreq(4096,1/SR)
for i in range(n):
    c=int(i/60*SR); a=np.zeros(4096); l0=max(0,c-2048); h0=min(len(m),c+2048); a[l0-c+2048:h0-c+2048]=m[l0:h0]; F=np.abs(np.fft.rfft(a*win))**2
    P[i,0]=(k_[max(0,c-400):c+800]**2).sum(); P[i,1:]=[F[(fr>=ed[j])&(fr<max(ed[j+1],ed[j]+12))].mean() for j in range(24)]
D=10*np.log10(P+1e-9); top=np.percentile(D,98,axis=0); V=np.clip((D-top+26)/26,0,1)**1.6; V[:,1:]=.25*np.roll(V[:,1:],1,1)+.5*V[:,1:]+.25*np.roll(V[:,1:],-1,1)
for i in range(1,n): V[i]=np.maximum(V[i],V[i-1]*.90)   # up at once, down softly
V=np.apply_along_axis(lambda a:np.convolve(np.pad(a,2,mode='edge'),[.1,.2,.4,.2,.1],'valid'),0,V)
json.dump([[round(float(x),3) for x in a] for a in V],open('beat.json','w')); print('done in %.0f s'%(time.time()-T0))
# How far every key and click stands out of the music, in the range where a click is heard
hf=lambda x:shape(x.mean(1),lambda f:hi(900,2)(f)*lo(6000,2)(f)); a_,b_=hf(SFX),hf(MUS); rel=lambda t:20*np.log10((np.sqrt((a_[int(t*SR):int((t+.03)*SR)]**2).mean())+1e-6)/(np.sqrt((b_[int((t-.02)*SR):int((t+.05)*SR)]**2).mean())+1e-6))
for n,o in [(k,v['t']) for k,v in TM['type'].items()]+[(k,TM[k]) for k in('enter','click','right','tab')]: r=[rel(t) for t in o]; print(f'{n:6s} above the music: middle {np.median(r):.0f} dB, least {min(r):.0f} dB at {o[int(np.argmin(r))]}')
