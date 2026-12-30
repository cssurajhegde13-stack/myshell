// The film: one thought at a time, cut on the beat (120 a minute, so a beat is half a second). Times are seconds.
import * as E from './engine.js';
import {make} from './windows.js';
const {W,H,mix,clamp,ss,sp,track,cam,glass,img,rect,text}=E;
export const LONG=72,SPEED=1;
const Y=1049,B=1072; // the middle and the foot of the bar
let U={},A={},win;
let BEAT;
// How loud the music is right now: the drum, and 24 parts from low to high.
const heard=t=>{const x=t*60,i=Math.floor(x),f=x-i,a=BEAT[clamp(i,0,BEAT.length-1)],b=BEAT[clamp(i+1,0,BEAT.length-1)];return a.map((v,n)=>mix(v,b[n],f))};
export async function ready(){
 BEAT=await (await fetch('beat.json')).json();
 const f=new FontFace('Inter','url(Inter.ttf)',{weight:'100 900'});document.fonts.add(await f.load());
 const k={bar:3,pills:3,pages:2,tools:2,more:2,reply:2,find0:2,find1:2,find2:2,ask0:3,ask1:3,ask2:3,big:6};
 for(const [d,q] of Object.entries(k))Object.assign(U,await E.views(d,q));
 const pics=await Promise.all(['img104','img25','img30','img105','img33','img19','img21','img101'].map(n=>E.load(`art/web/${n}.jpg`)));
 win=make(pics);const c=document.createElement('canvas');c.width=60;c.height=84;const x=c.getContext('2d');x.scale(3,3);x.beginPath();[[1.5,1],[1.5,21],[6.3,16.6],[9.4,24],[13,22.4],[10,15.4],[16.6,15.2]].forEach((p,i)=>i?x.lineTo(...p):x.moveTo(...p));x.closePath();x.fillStyle='#fff';x.strokeStyle='#111';x.lineWidth=1.5;x.lineJoin='round';x.fill();x.stroke();A.cur={bmp:c,w:20,h:28};
}
// ---------- The pill and everything it grows into: when, what, how wide, how high, how round
const v=n=>U[n];
const typed=(p,s,t0,rate)=>t=>{const n=clamp(Math.floor((t-t0)*rate),0,s.length);return n?v(`${p}:${s.slice(0,n)}`):null};
const vol=t=>v('pill-volume:'+(0.20+.03*Math.round(ss(9.5,9.95,t)*14)).toFixed(2));
const say_='Yes, see you at noon!';
const KEY=[[0,'pill-music'],[9.5,vol],[10,'pill-light'],[10.5,'pill-timer:1112'],[11,'pill-next'],[11.5,'pill-call'],[12,'pill-download'],[12.5,'pill-code'],[13.2,'pill-music'],
 [14.05,'home'],[16,'tool-notes-open'],[17,'tool-calculator'],[18,'tool-clock'],[18.5,'tool-calendar'],[19,'tool-workspaces-open'],[20.2,'pill-music'],
 [21.7,'pill-reply'],[22.8,t=>typed('reply',say_,23.1,12.5)(t)||v('reply')],[25.12,'pill-music'],[37.95,'tool-music'],[39.4,'tool-music-timed:1'],[44.2,'pill-music']].map(([t,n])=>{const f=typeof n=='string'?()=>v(n):n;return{t,f,n:typeof n=='string'?n:''}});
let PW,PH,PR;
const pill=t=>{if(!PW){const s=KEY.map(k=>k.f(k.t));PW=track([[0,s[0].w],...KEY.slice(1).map((k,i)=>[k.t,s[i+1].w,21,.86])]);PH=track([[0,s[0].h],...KEY.slice(1).map((k,i)=>[k.t,s[i+1].h,s[i+1].h>100||s[i].h>100?17:22,.88])]);PR=track([[0,s[0].r],...KEY.slice(1).map((k,i)=>[k.t,s[i+1].r,20,1])])}const w=PW(t),h=Math.max(30,PH(t));return{x:960-w/2,y:B-h,w,h,r:Math.min(PR(t),h/2)}};
function wave(o,x,y,t,a){if(!o.wave)return;const [X,Yy,w,h]=o.wave.at,c=o.wave.colour;for(let i=0;i<5;i++){const H=4+(h-4)*(.5+.5*Math.sin(t*(5.1+i*1.7)+i*2.1))*(.55+.45*Math.sin(t*2.3+i));const q=Math.max(4,H);rect({x:x+X+i*w/5,y:y+Yy+h/2-q/2,w:3,h:q,r:1.5},{col:[c[0],c[1],c[2],1],a})}}
function view(o,x,y,clip,op,t){const s=op.s??1,ox=op.ox??0.5;const at=(X,Yy)=>[x+(X-o.w*.5)*s+o.w*.5,y+Yy*s];const [bx,by]=at(0,0),c=op.casc!=null,row=(y,h)=>c?{row:[y/o.h,h/o.h,46/h]}:{};img(o,{x:bx,y:by,w:o.w*s,h:o.h*s},{...op,...row(0,o.h),clip});for(const q of o.sprites){const [sx,sy]=at(q.at[0],q.at[1]);img(q,{x:sx,y:sy,w:q.w*s,h:q.h*s},{...op,...row(q.at[1],q.h),clip})}wave(o,x,y,t,(op.a??1));if(o.caret&&t%1<.6&&y+o.caret[1]+o.caret[3]<(clip?.y??0)+(clip?.h??1e9))rect({x:x+o.caret[0],y:y+o.caret[1],w:2,h:o.caret[3],r:1},{col:[.3,.76,1],a:op.a})}
function pillDraw(t,a=1,bare){const b=pill(t);const deep=ss(60,300,b.h);
 if(!bare)glass(b,{a,r:b.r,lens:mix(12,24,deep),edge:mix(13,22,deep),tint:mix(.46,.52,deep),blur:mix(.55,.72,deep)});
 KEY.forEach((k,i)=>{const n=KEY[i+1]?.t??1e9;if(t<k.t||t>n+.2)return;const o=k.f(t);const in_=i?clamp((t-k.t-.04)/.24):1,out=clamp((t-n)/.13);const al=in_*(1-out)*a;if(al<=0)return;const big=o.h>100;const q=i?sp(t-k.t,15,.9):1;
  view(o,b.x+b.w/2-o.w/2,big?b.y:b.y+b.h/2-o.h/2,b,{a:big&&i?(1-out)*a*clamp((t-k.t)/.08):al,soft:big?0:(1-in_)*3.5+out*3,s:big?1:mix(.88,1,q),...(big&&i&&k.n!='tool-music-timed:1'&&k.n?{casc:(t-k.t)*(k.t>15.5&&k.t<20?1.9:1.25)-.03}:{})},t);if(k.n=='tool-music-timed:1')lyrics(t,b.x+b.w/2-o.w/2,b.y,b,al)});return b}
// ---------- The islands
const LEFT=['status','memory','cpu'],RIGHT=['apps','ai','disk','showdesktop'];
const QS=['18% of 2400','5 miles in km','how tall is the eiffel tower'],QT=[28.05,30.55,32.55],QR=[15,20,29],QE=[29.5,31.5,34];
const ask=t=>{for(let i=2;i>=0;i--)if(t>=QT[i]-.4&&t<QE[i]+.3){const n=clamp(Math.floor((t-QT[i])*QR[i]),0,QS[i].length);return v(`find-bar:${n?QS[i].slice(0,n):' '}/search`)}return v('find-bar: /search')};
function islands(t,p,fall){const list=[];let x=p.pw0;const go=(names,dir)=>{let e=dir<0?960-p.half-8:960+p.half+8;names.forEach((n,i)=>{const o=n=='search'?ask(t):U['bar/'+n];const k=sp(t-4.12-i*.09-(dir>0?.04:0),13,.82);const a=clamp((t-4.12-i*.09)/.2);const w=o.w,cx=dir<0?e-w/2:e+w/2;e+=dir*(w+8);if(a<=0)return;list.push({n,o,a,b:{x:mix(960,cx,k)-mix(40,w,Math.min(1,k))/2,y:Y-20,w:mix(40,w,Math.min(1.02,k)),h:40,r:20}})})};go([...LEFT,'search'],-1);go(RIGHT,1);
 for(const i of list)i.b.y+=fall;if(p.pour)E.drops([{...pill(t)},...list.map(i=>i.b)],p.pour,{lens:12,edge:13,tint:.46,blur:.55,a:p.a});
 for(const i of list){if(!p.pour)glass(i.b,{a:i.a,r:20,lens:11,edge:12,tint:.46,blur:.55});const X=i.b.x+i.b.w/2-i.o.w/2,ca=i.a*ss(.7,1,i.b.w/i.o.w);img(i.o,{x:X,y:i.b.y},{a:ca,clip:i.b});
  if(i.o.caret&&t%1<.6&&t>27&&t<35)rect({x:X+i.o.caret[0],y:i.b.y+i.o.caret[1],w:2,h:i.o.caret[3],r:1},{col:[.3,.76,1],a:ca});
  i.o.sprites.forEach(s=>img(s,{x:X+s.at[0],y:i.b.y+s.at[1],w:s.w,h:s.h},{a:ca}))}}
// ---------- Words of a song that does not exist
const SONG=[[['Lights','come','on'],['across','the','water']],[['Every','window'],['holds','a','star']],[['All','the','quiet','hours'],['keep','us','warm']],[['Morning','finds','us'],['where','we','are']]];
const SING=[39.6,41,42.4,43.6];
function lyrics(t,x,y,b,a){let yy=y+190-track([[0,0],...SING.slice(1).map((s,i)=>[s-.12,(i+1)*92,11,.9])])(t);const area={x:b.x+10,y:b.y+126,w:b.w-20,h:304,r:0};SONG.forEach((l,i)=>{const all=l.flat().length,len=1.15,on=t>=SING[i]-.1&&t<(SING[i+1]??99)-.1;let n=0;l.forEach((row,r)=>{let cx=x+27;row.forEach(w=>{const T=text(w,25,{weight:800,q:3});const s=SING[i]+n*len/all,k=clamp((t-s)/(len/all));const up=on?Math.sin(clamp((t-s)/.5)*Math.PI)*1.5:0;const near=1-ss(0,46,Math.max(area.y+20-(yy+r*33),yy+r*33+20-(area.y+area.h)));
   img(T,{x:cx-T.pad,y:yy+r*33-up},{a:a*near*(on?1:.36),wipe:on?k*(T.w+16)-8:-1,wsoft:8,low:.36,clip:area,soft:on?0:.6});cx+=T.adv+6.6;n++})});yy+=92})}
// ---------- Words that fill the picture
const INK='#1d1d1f',LIGHT='#f5f5f7',TRACK=-.045;
const card=c=>rect({x:0,y:0,w:W,h:H},{screen:1,col:c?[1,1,1,1]:[0,0,0,1]});
// It is there at once, a touch too large and out of focus, settles, and then never quite stands still.
function say(s,t,a,b,o={}){if(t<a||t>=b)return;const d=t-a,k=1-Math.exp(-(o.calm?6:13)*d),size=o.size??230,T=text(s,size*1.2,{weight:o.weight??800,track:o.track??TRACK,color:o.color??LIGHT}),z=mix(o.from??1.10,1,k)*(1+(o.drift??.022)*d)/1.2,w=T.w*z,h=T.h*z,x=o.left!=null?o.left-T.pad*z:(o.x??960)-w/2,y=(o.y??540)-h/2;img(T,{x,y,w,h},{screen:1,a:clamp(d/(o.calm?.35:.07))*(o.a??1),soft:(1-k)*7})}
// A line that arrives word by word, each on its beat.
function line(L,t,b,o={}){const size=o.size??210,f={weight:800,track:TRACK,color:o.color??LIGHT},all=text(L.map(l=>l[0]).join(' '),size,f).adv;let done='';for(const [s,a,col] of L){const x0=done?text(done+' ',size,f).adv+size*.012:0,w=text(s,size,f).adv;say(s,t,a,b,{...o,size,x:960-all/2+x0+w/2,color:col??f.color,drift:0,from:o.from??1.16});done+=(done?' ':'')+s}}
const shot=(z,dx,dy,sx,sy)=>{cam.x=dx-(sx-960)/z;cam.y=dy-(sy-540)/z;cam.z=z};
const at=(x,y)=>[(x-cam.x)*cam.z+960,(y-cam.y)*cam.z+540];
const wall=(t,p,o={})=>E.wall({a:p,b:p,ring:[0,0,99,0],wt:8+t*1.15,zoom:Math.pow(cam.z,.42)*1.06,pan:[(cam.x-960)/1080*.5,(cam.y-540)/1080*.35],...o});
const slow=(t,a,z,r=.014)=>z*Math.exp(r*(t-a));   // the camera never stops, and never hurries
const settle=(t,a,w=4.5)=>1-sp(t-a,w,1);
function cursor(x,y,a,click){if(a<=0)return;const s=2.1*(click>-.09&&click<.1?.84:1);img(A.cur,{x,y,w:20*s,h:28*s},{a,screen:1})}
let hw;const bar=(t,pour=0,a=1)=>{hw??=track([[0,124],...KEY.slice(1).map(k=>[k.t,Math.min(k.f(k.t).w,500)/2,21,.86])]);E.snap();islands(t,{half:hw(t),pour,a},0);return pillDraw(t,a,pour)};
// ---------- The shots, one after the other
const SHOTS=[
[0,t=>{card(0);say('This is a taskbar.',t,.5,2.5,{size:150,y:470,calm:1,from:1.03});say('This isn’t.',t,2.5,4,{size:150,y:470,from:1.05});
 const o=U['pill-music'],a=ss(.1,.6,t),k=1-settle(t,3,7.5),w=mix(1920,o.w,k),h=mix(72,46,k),y=mix(1008,B-46,k);rect({x:960-w/2,y,w,h,r:23*ss(.5,1,k)},{col:[.125,.125,.13,1],a});for(let i=0;i<9;i++)rect({x:960-20+(i-4)*58*(1-k),y:1024+k*8,w:40,h:40,r:9},{col:[.42,.42,.44,1],a:a*(1-ss(2.95,3.2,t))})}],
[4,t=>{shot(slow(t,4,1.0,.02),960,1080,960,1080);const u=t-4;wall(t,'dusk',{a:'night',b:'dusk',ring:[960/1080,Y/1080,2.3*Math.pow(u,.8),clamp(1-u*.9)],dim:mix(1.15,.9,ss(4,5,t))});bar(t,44*(1-ss(4.5,5.3,t))+.05);say('MyShell',t,4.5,6,{size:360,y:480,from:1.06})}],
[6,t=>{const k=(t-6)/2,e=k*k*(3-2*k);shot(4.9,mix(655,1235,mix(k,e,.55)),Y,960,560);wall(t,'dusk',{dim:.7});bar(t)}],
[8,t=>{card(1);line([['One',8],['pill.',8.5]],t,9,{size:330,color:INK})}],
[9,t=>{shot(slow(t,9,4.1,.018),960,Y,960,690);wall(t,'dusk',{dim:.62});bar(t);[['Music.',9],['Volume.',9.5],['Brightness.',10],['Timers.',10.5],['What’s next.',11],['Calls.',11.5],['Downloads.',12],['Codes.',12.5]].forEach(([s,a],i,L)=>say(s,t,a,L[i+1]?.[1]??13,{size:210,y:330,from:1.05}))}],
[13,t=>{card(0);say('Click it.',t,13,14,{size:330})}],
[14,t=>{const z=track([[14,1.10],[16,1.52,8,1],[17,1.60,8,1],[18,1.24,8,1],[18.5,1.42,8,1],[19,1.20,8,1]])(t);shot(slow(t,14,z,.004),960,B,1410,1040);const s=settle(t,14.05,3)*.20;wall(t,'sea',{dim:.85,zoom:1.12,side:[100,1250,.42,0]});E.turn(-.05-s*.5,0);bar(t);E.tilt();[['Home.',14.5],['Notes.',16],['Calculator.',17],['Clock.',18],['Calendar.',18.5],['Work-',19],['spaces.',19]].forEach(([s,a],i)=>say(s,t,a,[16,17,18,18.5,19,20,20][i],{size:168,left:96,y:i==5?455:i==6?615:530,from:1.04,drift:.01}))}],
[20,t=>{card(1);line([['Answer',20],['right there.',20.5]],t,21.5,{size:196,color:INK})}],
[21.5,t=>{const c=t>=22.75;shot(slow(t,21.5,2.15,.016),960,B-(c?30*(1-settle(t,22.75,5)):0),960,860);wall(t,'ember',{dim:.6});bar(t);const px=track([[0,1290],[21.9,1150,7,1],[23.1,1250,6,1],[24.4,1143,7,1]])(t),py=track([[0,985],[21.9,1043,7,1],[23.1,1000,6,1],[24.4,1047,7,1]])(t);cursor(...at(px,py),ss(21.8,22,t)*(1-ss(25.2,25.4,t)),t<24?t-22.72:t-25.05)}],
[25.5,t=>{card(0);say('Sent.',t,25.5,26.5,{size:400})}],
[26.5,t=>{card(1);line([['Ask it',26.5],['anything.',27,['#7b4dff','#e0559a','#ff8a4c']]],t,28,{size:230,color:INK})}],
[28,t=>ask_(t,0)],
[29.5,t=>{card(0);big('432',t,29.5,430,LIGHT,1)}],
[30.5,t=>ask_(t,1)],
[31.5,t=>{card(1);big('8.04672 km',t,31.5,300,INK,.8)}],
[32.5,t=>ask_(t,2)],
[34,t=>{card(0);big('330 metres',t,34,290,LIGHT,1)}],
[35.5,t=>card(0)],
[36,t=>{card(0);const G=['#3fe0a0','#a8f0c0','#58c8e8'];[['Every',36],['word,',36.5],['in',37],['time.',37.5]].forEach(([s,a],i)=>say(s,t,a,a+.5,{size:480,color:i==3?G:LIGHT,from:1.07}))}],
[38,t=>{shot(slow(t,38,1.42,.02),960,B,960,1012);wall(t,'forest',{dim:.62});dance(t);E.turn(-.13*settle(t,38,1.6));bar(t);E.tilt()}],
[41,t=>{const b=pill(t);shot(slow(t,41,3.05,.016),960,b.y+288,960,540);wall(t,'forest',{dim:.5});E.turn(.07*settle(t,41,.8));bar(t);E.tilt()}],
[44,t=>card(0)],
[44.5,t=>lens(t)],
[50,t=>{card(0);say('Even here.',t,50,51,{size:300})}],
[51,t=>{shot(slow(t,51,1.02,.022),960,540,960,540);wall(t,'sea',{dim:.92});E.turn(mix(.17,-.05,ss(50.4,54,t)),-.03);E.snap();const w=1420,h=w*win.files.h/win.files.w,c=win.files,b={x:960-w/2,y:540-h/2+20,w,h,r:16};glass(b,{r:16,tint:.34,blur:.6,lens:46,edge:30,rim:1,glow:1.4,sat:1.25,shadow:.55});img(c,{x:b.x,y:b.y,w,h},{casc:(t-51)*1.2,row:[0,1.2,.10],clip:b});E.tilt()}],
[53.55,t=>card(0)],
[54,t=>deck(t)],
[61,t=>more(t)],
[64,t=>close(t)]];
// An answer, as large as it goes
function big(s,t,a,size,color,z){const d=t-a,f={weight:800,track:-.05,color};E.counter(s,960,540-size*.68,size,t+.06,a,1e9,{font:f,w:17,step:.022})}
function ask_(t,i){const a=QT[i]-.05;shot(slow(t,a,1.86,.02),462,B,960,1020);wall(t,'violet',{dim:.62});bar(t);
 const n=clamp(Math.floor((t-QT[i])*QR[i]),0,QS[i].length),known=i==2&&t>33.6,now=known?'find-question':n?`find:${QS[i].slice(0,n)}`:null,hk=track([[0,368],[33.6,416,19,.9]])(t),b={x:60,y:1021-hk,w:800,h:hk,r:26};E.snap();glass(b,{tint:.52,blur:.72,lens:24,edge:22,r:26});if(now)view(U[now],b.x,b.y,b,{a:known?ss(33.6,33.75,t):1},.9)}
// The music, as light that rises from the foot of the picture.
function dance(t){const l=heard(t),a=ss(38,38.6,t),n=46,w=1920/n;for(let i=0;i<n;i++){const j=Math.abs(i-n/2+.5)/(n/2)*22,k=Math.floor(j),v=mix(l[1+k],l[Math.min(23,k+2)],j-k),h=(24+300*v)*ss(0,.6,t-38-Math.abs(i-n/2)*.01);rect({x:i*w+7,y:1090-h,w:w-14,h:h+20,r:(w-14)/2},{screen:1,a,col:[.75,1,.86,.26],col2:[.35,.9,.72,.04]})}}
// One lens, over words that everybody can read without it
function lens(t){shot(1,960,540,960,540);const z=1+.012*(t-44.5);wall(t,'sea',{dim:.95,zoom:1.05*z});say('Glass.',t,44.5,50,{size:520,y:450,from:1.03,drift:.012,calm:1});
 const tint=track([[0,0],[46.9,1,4.2,1],[48.7,.06,4.2,1]])(t),k=(t-44.7)/5.4,x=960+640*Math.cos(Math.PI*(1-k*1.02))*1.0,y=452+26*Math.sin(t*1.1),pop=1-settle(t,44.9,6);E.snap();const w=470*mix(.7,1,pop),h=470*mix(.7,1,pop);
 glass({x:x-w/2,y:y-h/2,w,h,r:h/2},{a:clamp((t-44.9)/.3),tint:tint*.74,blur:tint*.72,lens:150,edge:150,rim:1,glow:1.5,sat:1.2,shadow:.55});
 const s=ss(46.2,46.6,t),sw=620,sb={x:960-sw/2,y:868,w:sw,h:80,r:40};glass(sb,{a:s,tint:.38,blur:.6,lens:18,edge:22});rect({x:810,y:904,w:300,h:8,r:4},{col:[1,1,1,.28],a:s});rect({x:810,y:904,w:300*tint,h:8,r:4},{col:[.3,.76,1,1],a:s});rect({x:810+300*tint-16,y:892,w:32,h:32,r:16},{a:s});
 const c=text('Clear',27,{weight:600}),d=text('Tinted',27,{weight:600});img(c,{x:960-sw/2+32,y:889},{a:s});img(d,{x:960+sw/2-32-d.w,y:889},{a:s})}
const DECK=['photos','doc','chart','code','map'];
function pane(k,b,a=1,dark=0,r=12){const o=win[k];const s=Math.max(b.w/o.w,b.h/o.h);const sh={...b,r};glassShadow(sh,a);img(o,{x:b.x,y:b.y,w:o.w*s,h:o.h*s},{a,clip:sh,mul:[1-dark,1-dark,1-dark],screen:1});rect(b,{r,line:1.2,col:[1,1,1,.16],a,screen:1})}
const glassShadow=(b,a)=>{for(let i=0;i<4;i++)rect({x:b.x-6*i,y:b.y+10-4*i,w:b.w+12*i,h:b.h+10*i,r:b.r+8*i},{col:[0,0,0,.09],a,screen:1})};
const TILE={x:330,y:232,w:1260,h:760};
function deck(t){
 shot(slow(t,54,1,.006),960,540,960,540);wall(t,'ember',{dim:.55});E.log.list.push(0,0,0,0);
 say('Alt + Tab.',t,54,57.5,{size:128,y:135,from:1.05,drift:.004});say('Room for everything.',t,57.5,61,{size:128,y:135,from:1.05,drift:.004});
 const p=track([[0,0],[54.5,1,24,.86],[55,2,24,.86],[55.5,3,24,.86],[56,4,24,.86],[56.5,3,24,.86]])(t),open=sp(t-53.98,17,.86),a=1,T=TILE;
 const P=track([[0,0],[54.5,1,24,.86],[55,2,24,.86],[55.5,3,24,.86],[56,4,24,.86],[56.5,3,24,.86]]),lean=clamp((P(t+.01)-P(t-.01))/.02*.022,-.16,.16)+.22*Math.exp(-2.2*(t-54))*Math.cos(2.0*(t-54));E.turn(lean,(1-open)*.12);
 // Where the windows go when they share: one, two, then in a spiral
 const go=sp(t-57.5,14,.9),n3=sp(t-58.5,15,.9),n4=sp(t-59.5,15,.9),g=0;
 const half=T.w/2,q=T.h/2;const L={code:{x:T.x,y:T.y,w:half,h:T.h},doc:{x:T.x+half,y:T.y,w:half,h:T.h-q*n3},chart:{x:T.x+half+(1-n3)*half*1.6,y:T.y+q,w:half-half/2*n4,h:q},photos:{x:T.x+half*1.5+(1-n4)*half*1.6,y:T.y+q,w:half/2,h:q}};
 const order=DECK.map((k,i)=>({k,i,d:i-p})).sort((a,b)=>Math.abs(b.d)-Math.abs(a.d));
 if(t>57.5){order.sort((a,b)=>(a.k=='map'?-1:0)-(b.k=='map'?-1:0));}
 for(const {k,i,d} of order){const m=Math.abs(d),s=Math.pow(.8,Math.min(m,1))*Math.pow(.86,Math.max(0,m-1)),w=960*s*mix(.86,1,open),h=600*s*mix(.86,1,open),off=Math.sign(d)*(Math.min(m,1)*430+Math.max(0,m-1)*190)*open;const c={x:960+off-w/2,y:566-h/2,w,h};const l=L[k];const late=k=='chart'?ss(58.45,58.6,t):k=='photos'?ss(59.45,59.6,t):1;
  if(t<57.5)pane(k,c,a*clamp(3.4-m),Math.min(.66,m*.42),14);
  else if(!l||k=='chart'||k=='photos'){const f=1-ss(0,.2,t-57.5);if(f>0)pane(k,c,a*f,Math.min(.66,m*.42),14);if(l&&late)pane(k,l,a*late,0,2)}
  else{const e={x:mix(c.x,l.x,go),y:mix(c.y,l.y,go),w:mix(c.w,l.w,go),h:mix(c.h,l.h,go)};if(k!='doc'||1)pane(k,e,a,Math.min(.66,m*.42)*(1-clamp(go)),mix(14,2,clamp(go)))}}
 E.tilt();E.snap();
 if(t<57.7){const f=ss(54.2,54.4,t)*(1-ss(57.45,57.6,t));const i=clamp(Math.round(p),0,4),nm=text(win.names[DECK[i]],28,{weight:650});const w=nm.adv+64;glass({x:960-w/2,y:905,w,h:56,r:28},{a:f,tint:.5});img(nm,{x:960-nm.w/2,y:914},{a:f});DECK.forEach((k,j)=>{const n=clamp(1-Math.abs(p-j));rect({x:960-5*11+j*22+ -n*0,y:990,w:12,h:12,r:6},{a:f*mix(.35,1,n)})})}
 else{// A message arrives and nothing moves
  const o=U['pill-music'],u=U['pill-reply'];const k=sp(t-60,21,.88),f=ss(57.9,58.1,t);const w=mix(o.w,u.w,k)*1.25,h=mix(o.h,u.h,k)*1.25,b={x:960-w/2,y:962-h,w,h,r:Math.min(h/2,30)};glass(b,{a:f,tint:.55,lens:14,edge:15});const i=clamp((t-60.05)/.18);const sc=(v,al)=>{const X=960-v.w*1.25/2,Yy=b.y+h/2-v.h*1.25/2;img(v,{x:X,y:Yy,w:v.w*1.25,h:v.h*1.25},{a:al*f,clip:b});for(const s of v.sprites)img(s,{x:X+s.at[0]*1.25,y:Yy+s.at[1]*1.25,w:s.w*1.25,h:s.h*1.25},{a:al*f,clip:b})};sc(o,1-i);sc(u,i)}
}
// Half a second each: the word, and the real thing beside it, as large as it goes
const MORE=[['Screen-/shots.','sketch','violet',1.05,.10],['Clipboard.','clips','forest',1.6,-.10],['Weather.','weather','dusk',2.1,.10],['Mail.','tool-mail-list','ember',2.05,-.10],['Tasks.','tool-tasks','sea',1.55,.10],['17 looks.','settings-look','violet',1.2,-.10]];
function more(t){const i=clamp(Math.floor((t-61)*2+1e-6),0,5),[word,n,p,z0,lean]=MORE[i],a=61+i*.5,o=U[n],k=1-settle(t,a,11),z=z0*mix(.90,1,k)*(1+.05*(t-a));
 shot(1,960,540,960,540);wall(t*1+i*7,p,{dim:.82,zoom:1.15,side:[100,1250,.42,0]});const w=o.w*z,h=o.h*z,side=Math.max(...word.split('/').map(q=>text(q,180,{weight:800,track:TRACK}).adv))+190,b={x:Math.max(Math.min(1390,1880-w/2)-w/2,side),y:Math.max(540-h/2,70),w,h,r:24*Math.min(1.6,z)};E.turn(lean*(1-.35*(t-a)),0);E.snap();glass(b,{tint:.55,blur:.7,lens:26,edge:26});img(o,{x:b.x,y:b.y,w,h},{clip:b});for(const q of o.sprites)img(q,{x:b.x+q.at[0]*z,y:b.y+q.at[1]*z,w:q.w*z,h:q.h*z},{clip:b});E.tilt();
 const l=word.split('/');l.forEach((s,j)=>say(s,t,a,a+.5,{size:180,left:96,y:540+(j-(l.length-1)/2)*165,from:1.05}))}
function close(t){card(0);const cy=300,q=92,C=[[.36,.82,1],[.62,.90,1],[.18,.62,.95],[.45,.76,1]];
 for(let i=0;i<4;i++){const k=1-settle(t,64+i*.06,13),X=960+(i%2?1:-1)*(q/2+8),Yy=cy+(i>1?1:-1)*(q/2+8),z=q*mix(.6,1,k),c=C[i];rect({x:X-z/2,y:Yy-z/2,w:z,h:z,r:26*z/q},{col:[c[0],c[1],c[2],1],col2:[c[0]*.55,c[1]*.68,c[2]*.92,1],a:clamp(k*2)});rect({x:X-z/2,y:Yy-z/2,w:z,h:z,r:26*z/q},{line:2,col:[1,1,1,.65],col2:[1,1,1,.12],a:clamp(k*2)})}
 say('MyShell',t,64,99,{size:250,y:545,from:1.05,drift:.003});line([['Free.',66],['Open source.',66.5],['For Windows 11.',67]],t,99,{size:66,y:735,from:1.04});
 say('cssurajhegde13-stack.github.io/myshell',t,68,99,{size:36,y:850,weight:600,track:-.01,color:['#6fd0ff','#4cc2ff'],calm:1,from:1,drift:0});say('An early version. Built on Smooth by fursonek and contributors. Scenes staged with made-up data.',t,68.5,99,{size:22,y:1010,weight:500,track:0,color:'#ffffff80',calm:1,from:1,drift:0})}
// ---------- One picture of the film
const WHITE=[[8,9],[20,21.5],[26.5,28],[31.5,32.5]];
function scene(t){E.begin(Math.round(t*60));let i=SHOTS.length-1;while(t<SHOTS[i][0])i--;SHOTS[i][1](t);E.tilt()}
export function draw(t,open=.0095){   // the shutter closes before the next picture, so nothing of the next shot gets into this one
 const L=E.log,go=(u,first)=>{L.list=[];scene(u);E.look(first);return L.list};let n=1;const a=go(t,1),b=go(t+open);let far=0;if(a.length!=b.length)far=40;else for(let i=0;i<a.length;i++){const d=Math.abs(a[i]-b[i]);if(d>far&&d<900)far=d}n=clamp(Math.ceil(far/1.15)+1,2,30);for(let i=1;i<n-1;i++)go(t+open*i/(n-1));
 E.end(1-ss(70.8,71.8,t),[0,0,99,0],WHITE.some(([a,b])=>t>=a-1e-6&&t<b-1e-6)?0:.45);return n;
}
