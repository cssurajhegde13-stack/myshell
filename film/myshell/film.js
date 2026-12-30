// The film: what can be seen and when. Times are seconds, 120 beats a minute. Keys and clicks come from times.json, which music.py plays.
import * as E from './engine.js';
import {make} from './windows.js';
const {W,H,mix,clamp,ss,sp,track,cam,glass,img,rect,text}=E;
export const LONG=92,SPEED=1;
// Without words, for the short clips on the page; the camera then also looks straight at things.
const plain=typeof location!='undefined'&&/plain/.test(location.search);
const Y=1049,B=1072; // the middle and the foot of the bar
let U={},A={},win,BEAT,TM;
const heard=t=>{const x=t*60,i=Math.floor(x),f=x-i,a=BEAT[clamp(i,0,BEAT.length-1)],b=BEAT[clamp(i+1,0,BEAT.length-1)];return a.map((v,n)=>mix(v,b[n],f))};
export async function ready(){
 [BEAT,TM]=await Promise.all(['beat.json','times.json'].map(async f=>(await fetch(f)).json()));
 for(const [n,u,o] of [['Inter','Inter.ttf',{weight:'100 900'}],['Lucide','Lucide.ttf',{}]]){const f=new FontFace(n,`url(${u})`,o);document.fonts.add(await f.load())}
 const k={bar:3,pills:3,pages:2,tools:2,more:2,menus:3,bars:3,reply:2,find0:2,find1:2,find2:2,ask0:3,ask1:3,ask2:3,big:6};
 for(const [d,q] of Object.entries(k))Object.assign(U,await E.views(d,q));
 const pics=await Promise.all(['img104','img25','img30','img105','img33','img19','img21','img101'].map(n=>E.load(`art/web/${n}.jpg`)));
 win=make(pics);const c=document.createElement('canvas');c.width=80;c.height=112;const x=c.getContext('2d');x.scale(4,4);x.beginPath();[[1.5,1],[1.5,21],[6.3,16.6],[9.4,24],[13,22.4],[10,15.4],[16.6,15.2]].forEach((p,i)=>i?x.lineTo(...p):x.moveTo(...p));x.closePath();x.fillStyle='#fff';x.strokeStyle='#111';x.lineWidth=1.5;x.lineJoin='round';x.fill();x.stroke();A.cur={bmp:c,w:20,h:28};
 const pl=document.createElement('canvas');pl.width=pl.height=360;const y=pl.getContext('2d');y.scale(3.6,3.6);y.fillStyle='#fff';y.beginPath();y.moveTo(6,46);y.lineTo(94,8);y.lineTo(60,92);y.lineTo(44,60);y.closePath();y.fill();y.fillStyle='#cfe6ff';y.beginPath();y.moveTo(94,8);y.lineTo(44,60);y.lineTo(60,92);y.closePath();y.fill();A.plane={bmp:pl,w:100,h:100};
 KEYS();
}
// ---------- Letters
const INK='#ffffff',TRACK=-.045;
const ICON={music:0xe122,vol:0xe1ab,sun:0xe178,timer:0xe1e0,cal:0xe063,phone:0xe133,down:0xe0b2,key:0xe4a3};
const icon=(n,s,c='#fff')=>text(String.fromCodePoint(ICON[n]),s,{font:'Lucide',weight:400,track:0,color:c,q:2});
// It is there at once, a touch too large and out of focus, settles, and then never quite stands still.
function say(s,t,a,b,o={}){if(plain||t<a||t>=b)return;const d=t-a,k=1-Math.exp(-(o.calm?5:12)*d),size=o.size??230,T=text(s,size*1.2,{weight:o.weight??800,track:o.track??TRACK,color:o.color??INK}),z=mix(o.from??1.12,1,k)*(1+(o.drift??.022)*d)/1.2,w=T.w*z,h=T.h*z,e=o.out?ss(b-.22,b,t):0,x=o.left!=null?o.left-T.pad*z:(o.x??960)-w/2,y=(o.y??540)-h/2-e*size*.25;img(T,{x,y,w,h},{screen:1,a:clamp(d/(o.calm?.35:.07))*(o.a??1)*(1-e),soft:(1-k)*7+e*6})}
// Words that rise out of a line, one after the other, and leave upwards.
function rise(L,t,b,o={}){if(plain||t<L[0][1]||t>b+.3)return;const size=o.size??200,f={weight:800,track:TRACK},q=s=>text(s,size,f).adv,gap=size*.24,all=L.reduce((n,l)=>n+q(l[0]),0)+gap*(L.length-1);let x=o.left??(o.x??960)-all/2;const y0=(o.y??540)-size*.68;
 L.forEach(([s,a,col],i)=>{const T=text(s,size,{...f,color:col??INK}),k=sp(t-a,13,.72),e=clamp((t-b-i*.02)/.26),g=e*e;if(t>a&&e<1){const yy=y0+(1-k)*size*1.15-g*size*1.2;img(T,{x:x-T.pad,y:yy},{screen:1,ang:(1-k)*.10,clip:{x:x-size*.5,y:y0-size*.12,w:T.adv+size,h:size*1.42,r:0},a:clamp((t-a)/.07)})}x+=q(s)+gap})}
// Lenses of glass that drift over the words
function orbs(t,L){if(plain)return;E.snap();L.forEach(([x,y,r,vx,vy],i)=>{const X=x+vx*t+18*Math.sin(t*1.1+i*2),Yy=y+vy*t+14*Math.cos(t*.9+i);glass({x:X-r,y:Yy-r,w:2*r,h:2*r,r},{screen:1,tint:0,blur:0,lens:r*.62,edge:r*.8,rim:1.1,glow:1.6,sat:1.25,shadow:.34})})}
// ---------- Camera, pointer and what a click sets off
const shot=(z,dx,dy,sx,sy)=>{cam.x=dx-(sx-960)/z;cam.y=dy-(sy-540)/z;cam.z=z};
const at=(x,y)=>[(x-cam.x)*cam.z+960,(y-cam.y)*cam.z+540];
const slow=(t,a,z,r=.014)=>z*Math.exp(r*(t-a));   // the camera never stops, and never hurries
const settle=(t,a,w=4.5)=>1-sp(t-a,w,1);
const press=t=>{let m=1;for(const c of [...TM.click,...TM.right]){const d=t-c;if(d>-.08&&d<.3)m=Math.min(m,d<0?mix(1,.8,(d+.08)/.08):mix(.8,1,sp(d,26,.5)))}return m};
function cursor(x,y,a,t,s=2.3){if(a<=0)return;const k=s*press(t);img(A.cur,{x,y,w:20*k,h:28*k},{a,screen:1})}
function burst(x,y,d,col=[1,1,1],s=1){if(d<=0||d>.6)return;const k=1-Math.pow(1-d/.6,3),r=(10+74*k)*s;rect({x:x-r,y:y-r,w:2*r,h:2*r,r},{screen:1,line:7*(1-k)*s+.5,col:[...col,1],a:(1-k)*.95});for(let i=0;i<8;i++){const g=i*Math.PI/4+.4,q=(34+66*k)*s,l=20*(1-k)*s+1;rect({x:x+Math.cos(g)*q-l/2,y:y+Math.sin(g)*q-2.5*s,w:l,h:5*s,r:3},{screen:1,ang:g,col:[...col,1],a:1-k})}}
const back=(t,p,o)=>E.mesh([p],t*1.5+3,o);
// One colour runs over the other from where something happened
const flood=(t,list,x,y,o={})=>{let i=0;while(i<list.length-1&&t>=list[i+1][1])i++;const from=Math.max(0,i-2),L=list.slice(from,i+1);E.mesh(L.map(l=>l[0]),t*1.5+3,{...o,rings:L.slice(1).map(l=>{const u=t-l[1];return{x,y,r:(o.v??2.9)*Math.pow(u,.72),s:clamp(1-u*1.5)}})})};
// ---------- The pill and everything it grows into
const v=n=>U[n];
const typed=(p,n)=>t=>{const {s,t:L}=TM.type[n];let i=0;while(i<L.length&&t>=L[i])i++;return i?v(`${p}:${s.slice(0,i)}`):null};
const P0=13,PS=.75;
const vol=t=>v('pill-volume:'+(0.20+.03*Math.round(ss(P0+PS,P0+2*PS-.1,t)*14)).toFixed(2));
let KEY=[];const KEYS=()=>{KEY=[[0,'pill-music'],[13.75,vol],[14.5,'pill-light'],[15.25,'pill-timer:1112'],[16,'pill-next'],[16.75,'pill-call'],[17.5,'pill-download'],[18.25,'pill-code'],[19,'pill-music'],[19.55,'home'],[28,'pill-music'],[45.05,'tool-music'],[46.5,'tool-music-timed:1'],[52,'pill-music']].map(([t,n])=>{const f=typeof n=='string'?()=>v(n):n;return{t,f,n:typeof n=='string'?n:''}})};
let PW,PH,PR;
const pill=t=>{if(!PW){const s=KEY.map(k=>k.f(k.t));PW=track([[0,s[0].w],...KEY.slice(1).map((k,i)=>[k.t,s[i+1].w,20,.72])]);PH=track([[0,s[0].h],...KEY.slice(1).map((k,i)=>[k.t,s[i+1].h,s[i+1].h>100||s[i].h>100?16:22,.84])]);PR=track([[0,s[0].r],...KEY.slice(1).map((k,i)=>[k.t,s[i+1].r,20,1])])}const w=PW(t),h=Math.max(30,PH(t));return{x:960-w/2,y:B-h,w,h,r:Math.min(PR(t),h/2)}};
function wave(o,x,y,t,a){if(!o.wave)return;const [X,Yy,w,h]=o.wave.at,c=o.wave.colour;for(let i=0;i<5;i++){const H=4+(h-4)*(.5+.5*Math.sin(t*(5.1+i*1.7)+i*2.1))*(.55+.45*Math.sin(t*2.3+i));const q=Math.max(4,H);rect({x:x+X+i*w/5,y:y+Yy+h/2-q/2,w:3,h:q,r:1.5},{col:[c[0],c[1],c[2],1],a})}}
function view(o,x,y,clip,op,t){const s=op.s??1,ox=op.ox??0.5;const at=(X,Yy)=>[x+(X-o.w*.5)*s+o.w*.5,y+Yy*s];const [bx,by]=at(0,0),c=op.casc!=null,row=(y,h)=>c?{row:[y/o.h,h/o.h,46/h]}:{};img(o,{x:bx,y:by,w:o.w*s,h:o.h*s},{...op,...row(0,o.h),clip});for(const q of o.sprites){const [sx,sy]=at(q.at[0],q.at[1]);img(q,{x:sx,y:sy,w:q.w*s,h:q.h*s},{...op,...row(q.at[1],q.h),clip})}wave(o,x,y,t,(op.a??1));if(o.caret&&t%1<.6&&y+o.caret[1]+o.caret[3]<(clip?.y??0)+(clip?.h??1e9))rect({x:x+o.caret[0],y:y+o.caret[1],w:2,h:o.caret[3],r:1},{col:[.3,.76,1],a:op.a})}
function pillDraw(t,a=1,bare){const b=pill(t);const deep=ss(60,300,b.h);
 if(!bare)glass(b,{a,shadow:mix(.26,.5,deep),r:b.r,lens:mix(12,24,deep),edge:mix(13,22,deep),tint:mix(.46,.56,deep),blur:mix(.55,.78,deep)});
 KEY.forEach((k,i)=>{const n=KEY[i+1]?.t??1e9;if(t<k.t||t>n+.2)return;const o=k.f(t);const in_=i?clamp((t-k.t-.04)/.24):1,out=clamp((t-n)/.13);const al=in_*(1-out)*a;if(al<=0)return;const big=o.h>100;const q=i?sp(t-k.t,15,.9):1;
  view(o,b.x+b.w/2-o.w/2,big?b.y:b.y+b.h/2-o.h/2,b,{a:big&&i?(1-out)*a*clamp((t-k.t)/.08):al,soft:big?0:(1-in_)*3.5+out*3,s:big?1:mix(.88,1,q),...(big&&i&&k.n!='tool-music-timed:1'&&k.n?{casc:(t-k.t)*1.3-.03}:{})},t);if(k.n=='tool-music-timed:1')lyrics(t,b.x+b.w/2-o.w/2,b.y,b,al)});return b}
// The messages have a pill of their own, right of the one with the music.
const NEWS=[[29.6,'bar-card/news'],[30.6,t=>typed('reply','reply')(t)||v('reply')],[33.25,'bar-news/news'],[33.75,null]];
let NW,NH;const news=t=>{NW??=track([[0,0],[29.6,331,17,.62],[30.6,420,18,.8],[33.25,91,18,.8],[33.75,0,20,1]]);NH??=track([[0,46],[30.6,181,17,.8],[33.25,46,20,.9]]);const w=Math.max(0,NW(t)),h=NH(t);return{x:960+pill(t).w/2+8,y:B-h,w,h,r:Math.min(h/2,24)}};
function newsDraw(t){const b=news(t);if(b.w<6)return;const a=clamp(b.w/50);glass(b,{a,r:b.r,lens:mix(12,22,ss(60,180,b.h)),edge:mix(13,20,ss(60,180,b.h)),tint:.5,blur:.65});NEWS.forEach(([k,n],i)=>{const e=NEWS[i+1]?.[0]??1e9;if(!n||t<k||t>e+.15)return;const o=typeof n=='string'?v(n):n(t),al=clamp((t-k-.03)/.16)*(1-clamp((t-e)/.12));view(o,b.x+(i==1?0:b.w/2-o.w/2),i==1?b.y:b.y+b.h/2-o.h/2,b,{a:al*a,soft:(1-clamp((t-k)/.2))*3},t)})}
// ---------- The islands
const LEFT=['status','memory','cpu'],RIGHT=['apps','ai','disk'];
const QN=['q0','q1','q2'],QT=[36,38.25,40.2],QE=[37.4,39.6,42.45];
const ask=t=>{for(let i=2;i>=0;i--)if(t>=QT[i]-.3&&t<QE[i]+.3){const {s,t:L}=TM.type[QN[i]];let n=0;while(n<L.length&&t>=L[n])n++;return v(`find-bar:${n?s.slice(0,n):' '}/search`)}return v('find-bar: /search')};
const T0=4.55;
function islands(t,p){const list=[];const go=(names,dir)=>{let e=dir<0?960-p.half-8:960+p.half+8+(p.news?p.news+8:0);names.forEach((n,i)=>{const o=n=='search'?ask(t):n=='apps'&&t>29.6&&t<33.3?U['bar-unread/apps']:U['bar/'+n];const d=t-T0-i*.09-(dir>0?.04:0),k=sp(d,12,.68);const a=clamp(d/.2);const w=o.w,cx=dir<0?e-w/2:e+w/2;e+=dir*(w+8);if(a<=0)return;list.push({n,o,a,b:{x:mix(960,cx,k)-mix(40,w,Math.min(1,k))/2,y:Y-20,w:mix(40,w,Math.min(1.02,k)),h:40,r:20}})})};go([...LEFT,'search'],-1);go(RIGHT,1);
 if(p.pour)E.drops([{...pill(t)},...list.map(i=>i.b)],p.pour,{lens:12,edge:13,tint:.46,blur:.55,a:p.a});
 for(const i of list){if(!p.pour)glass(i.b,{a:i.a,r:20,lens:11,edge:12,tint:.46,blur:.55,shadow:.26});const X=i.b.x+i.b.w/2-i.o.w/2,ca=i.a*ss(.7,1,i.b.w/i.o.w);img(i.o,{x:X,y:i.b.y},{a:ca,clip:i.b});
  if(i.n=='search'&&i.o.caret&&t%1<.6&&t>35.5&&t<43)rect({x:X+i.o.caret[0],y:i.b.y+i.o.caret[1],w:2,h:i.o.caret[3],r:1},{col:[.3,.76,1],a:ca});
  i.o.sprites.forEach(s=>img(s,{x:X+s.at[0],y:i.b.y+s.at[1],w:s.w,h:s.h},{a:ca}))}}
let hw;const bar=(t,pour=0,a=1)=>{hw??=track([[0,124],...KEY.slice(1).map(k=>[k.t,Math.min(k.f(k.t).w,500)/2,20,.8])]);E.snap();const n=t>29&&t<35?news(t).w:0;islands(t,{half:hw(t),pour,a,news:n});const b=pillDraw(t,a,pour);if(n)newsDraw(t);return b};
// ---------- 0  A keyboard, a sentence, and one key
const ROWS=['qwertyuiop','asdfghjkl','zxcvbnm,.'],HUE=[[1,.24,.52],[1,.52,.22],[.75,.24,1],[.20,.55,1],[0,.80,.70],[1,.76,.2]];
const KB=(()=>{const L=[];ROWS.forEach((r,j)=>[...r].forEach((c,i)=>L.push({c,x:438+j*28+i*98,y:640+j*98,w:86,h:86})));L.push({c:'⏎',x:438+28+9*98,y:738,w:172,h:86},{c:' ',x:438+56+2*98,y:934,w:98*5-12,h:86});return L})();
function keys(t,only){const S=TM.type.open;KB.forEach((k,n)=>{let hit=9,h=n%6;S.s.split('').forEach((c,i)=>{const d=t-S.t[i];if(c.toLowerCase()==k.c&&d>-.05)hit=Math.min(hit,d)});if(k.c=='⏎'){const d=t-TM.enter[0];if(d>-.09)hit=d;h=0}
  const e=clamp((t-.02-Math.hypot(k.x-900,k.y-800)/2600)/.3),down=hit<0?mix(1,0,-hit/.09):hit<.05?1:Math.exp(-(hit-.05)*13),glow=hit<0?0:Math.exp(-hit*4.2),c=HUE[h],y=k.y+down*11+(1-e)*60,a=e*(only?k.c=='⏎'?1:only:1);
  rect({x:k.x,y:k.y+12+(1-e)*60,w:k.w,h:k.h,r:20},{col:[.03,.02,.10,1],a:a*.9});if(glow>.03)rect({x:k.x-16,y:y-16,w:k.w+32,h:k.h+32,r:34},{col:[...c,.30],a:glow*a});
  rect({x:k.x,y,w:k.w,h:k.h,r:20},{col:[mix(.23,c[0],glow),mix(.20,c[1],glow),mix(.46,c[2],glow),1],col2:[mix(.15,c[0]*.8,glow),mix(.13,c[1]*.8,glow),mix(.33,c[2]*.8,glow),1],a});rect({x:k.x,y,w:k.w,h:k.h,r:20},{line:1.6,col:[1,1,1,.42],col2:[1,1,1,.06],a});
  const T=text(k.c=='⏎'?'Enter':k.c.toUpperCase(),k.c=='⏎'?32:36,{weight:650,q:3});if(k.c!=' ')img(T,{x:k.x+k.w/2-T.w/2,y:y+k.h/2-T.h/2},{a:a*mix(.82,1,glow)})})}
const caretX=(()=>{let f;return t=>{if(!f){const S=TM.type.open,q=n=>text(S.s.slice(0,n)||' ',150,{weight:800,track:TRACK}).adv*(n?1:0);f=track([[0,0],...S.t.map((a,i)=>[a,q(i+1),46,.9])])}return f(t)}})();
function open_(t){const push=sp(t-3.02,9,1);back(t,'night',{dim:.95,zoom:1.1});shot(mix(slow(t,0,.98,.02),2.5,push),mix(960,1434,push),mix(560,781,push),960,540);E.turn(0,mix(-.30,-.12,push));keys(t,1-push*.75);E.tilt();
 const S=TM.type.open,f={weight:800,track:TRACK},all=text(S.s,150,f).adv,x0=960-all/2,out=1-push;let n=0;S.s.split('').forEach((c,i)=>{const a=S.t[i];if(t<a||c==' ')return;const k=sp(t-a,24,.6),al=clamp((t-a)/.05)*out,x=text(S.s.slice(0,i+1),150,f).adv-text(c,150,f).adv,G=i>17?['#ff5f9e','#ff8b4a','#ffc24a','#5fd4ff','#8b7bff','#ff5f9e'][i-18]:INK,T=text(c,150,{...f,color:G});img(T,{x:x0+x-T.pad,y:150+(1-k)*34-push*190},{screen:1,a:al,ang:(1-k)*.12})});
 rect({x:x0+caretX(t)+10,y:172-push*190,w:8,h:134,r:4},{screen:1,col:[.36,.78,1,1],a:out*(t<.5?(t%.5<.3?1:0):1)*ss(.05,.12,t)});
 if(t>3.5){const d=t-3.5;const [x,y]=at(1434,781);for(let i=0;i<3;i++){const r=1500*Math.pow(clamp((d-i*.06)/.7),.8);rect({x:x-r,y:y-r,w:2*r,h:2*r,r},{screen:1,line:60*(1-d)+4,col:[...HUE[(i*2)%6],1],a:.9*(1-d*1.3)})}rect({x:0,y:0,w:W,h:H},{screen:1,col:[1,1,1,1],a:ss(.36,.5,d)*.95})}}
// ---------- 4  The name, and where it comes from
const TILES=[[.36,.82,1],[.70,.92,1],[.20,.60,1],[.45,.76,1]];
function logo(t,a,cx,cy,q){for(let i=0;i<4;i++){const k=sp(t-a-i*.07,10,.62),l=clamp((t-a-i*.07)/.12);if(l<=0)continue;const dx=i%2?1:-1,dy=i>1?1:-1,X=cx+dx*(q/2+q*.09)+dx*(1-k)*520,Yy=cy+dy*(q/2+q*.09)+dy*(1-k)*300,z=q*mix(.5,1,k),c=TILES[i],b={x:X-z/2,y:Yy-z/2,w:z,h:z,r:z*.29};rect({x:b.x,y:b.y+z*.12,w:z,h:z,r:b.r},{screen:1,ang:(1-k)*dx*1.6,col:[0,0,0,.18],a:l});rect(b,{screen:1,ang:(1-k)*dx*1.6,col:[...c,1],col2:[c[0]*.55,c[1]*.72,1,1],a:l});rect(b,{screen:1,ang:(1-k)*dx*1.6,line:z*.022,col:[1,1,1,.8],col2:[1,1,1,.12],a:l})}}
function name_(t){shot(slow(t,4,1,.02),960,1080,960,1080);flood(t,[['night',0],['candy',3.98],['sunset',4.22],['sky',4.46]],960,Y,{v:3.1,dim:.94});bar(t,44*(1-ss(5,5.8,t))+.05);logo(t,4.35,960,285,104);if(!plain)E.title('MyShell',960,428,300,t,4.75,7.7,{center:1})}
const SMOOTH=['#8fe9ff','#ffffff','#ffd7f0'];
function built(t){back(t,'grape',{dim:.86});rise([['Built',8],['on',8.12],['Smooth.',8.25,SMOOTH]],t,9.7,{size:236,y:470});rise([['The',8.75],['open-source',8.79],['shell',8.83],['by',8.87],['fursonek.',8.91]],t,9.7,{size:74,y:672});
 rise([['Then',10],['taken',10.12],['further.',10.25,['#ffd86b','#ff9a5a','#ffffff']]],t,10.95,{size:196,y:540});orbs(t-8,[[150,190,120,46,10],[1700,860,170,-40,-14],[1330,170,70,60,8]])}
// ---------- 11  One bar, one pill
function walk(t){const k=(t-11)/2,e=ss(0,1,k),z=mix(3.4,4.5,e);shot(z,mix(330,960,Math.pow(e,.8)),Y,960,mix(610,690,e));flood(t,[['ocean',0]],960,Y,{dim:.86});bar(t);rise([['One',11],['bar.',11.12]],t,11.9,{size:230,y:270});rise([['One',12],['pill.',12.12]],t,12.75,{size:230,y:270})}
const STATES=[['Music.','music','berry'],['Volume.','vol','sunset'],['Brightness.','sun','candy'],['Timers.','timer','grape'],['What’s next.','cal','sky'],['Calls.','phone','ocean'],['Downloads.','down','aurora'],['Codes.','key','lime']];
function states(t){const z=slow(t,13,4.5,.012),u=(t-P0)/PS,i=clamp(Math.floor(u),0,7);shot(z,960,Y,960,690);flood(t,[['ocean',0],...STATES.map((s,j)=>[s[2],P0+j*PS])],960,690,{dim:.9,v:2.7});bar(t);
 STATES.forEach(([s,ic],j)=>{const a=P0+j*PS,b=a+PS-.04;if(plain||t<a||t>b+.3)return;const size=176,T=text(s,size,{weight:800,track:TRACK}),I=icon(ic,120),all=T.adv+190,k=sp(t-a,15,.66),e=clamp((t-b)/.2),g=e*e,y=250+(1-k)*150-g*170,x=960-all/2,al=clamp((t-a)/.08)*(1-e);
  const r=74*mix(.3,1,k);rect({x:x+66-r,y:y+18-r,w:2*r,h:2*r,r:44*r/74},{screen:1,ang:(1-k)*-.6,col:[1,1,1,.24],a:al});img(I,{x:x+66-I.w/2,y:y+18-I.h/2+3},{screen:1,a:al,ang:(1-k)*-.6});img(T,{x:x+176-T.pad,y:y-size*.66},{screen:1,a:al})})}
// ---------- 19  It opens
function home(t){const k=sp(t-19.5,6.5,1);shot(mix(slow(t,13,4.5,.012),1.13,k)*(1+.012*(t-19)),960,mix(Y,B,k),mix(960,1360,k),mix(690,1058,k));flood(t,[['lime',0],['candy',19.5]],960,690,{dim:mix(.9,.8,k)});E.turn(-.10*sp(t-19.5,4,1)+.05*(t-19.5)*k);bar(t);E.tilt();rise([['Click.',19.62]],t,20.2,{size:230,left:110,y:440});rise([['Home.',20.25]],t,20.95,{size:230,left:110,y:440});
 const p=at(960,Y),d=t-19.5,x=mix(1190,970,sp(t-19.02,9,1))+(d>0?(p[0]-960)*k:0);cursor(x,mix(980,700,sp(t-19.02,9,1))+(d>0?230*k:0),ss(19,19.12,t)*(1-ss(20,20.3,t)),t,3.2);burst(964,694,d,[1,1,1],1.5)}
// ---------- 21  Seven tools, one row of buttons
const TOOLS=[['Workspaces.','tool-workspaces-open',1,'sunset'],['Notes.','tool-notes-open',2,'grape'],['Calculator.','tool-calculator',3,'ocean'],['Clock.','tool-clock',4,'candy'],['Calendar.','tool-calendar',5,'sky'],['Downloads.','tool-downloads',7,'aurora'],['Tasks.','tool-tasks',9,'berry']];
const STEP=1750;let TX;
function tools(t){TX??=track([[0,0],...TOOLS.slice(1).map((x,i)=>[21+i+1,i+1,15,.86])]);const x=TX(t),vx=(TX(t+.01)-TX(t-.01))/.02,i=clamp(Math.floor(t-21+1e-6),0,6);
 E.mesh([TOOLS[clamp(Math.floor(x),0,6)][3],TOOLS[clamp(Math.floor(x)+1,0,6)][3]],t*1.5+3,{dim:.86,pan:[x*.35,0],rings:[{x:W+1900-(x-Math.floor(x))*(W+1900)*1.0,y:540,r:(x-Math.floor(x))*1.9,s:0}]});
 E.snap();E.turn(clamp(vx*.022,-.2,.2)-.05,0);
 TOOLS.forEach(([s,n,ic],j)=>{const d=j-x;if(Math.abs(d)>1.3)return;const o=v(n),z=Math.min(1.42,900/o.h,900/o.w)*slow(t,21+j,1,.02),w=o.w*z,h=o.h*z,X=1330+d*STEP,b={x:X-w/2,y:540-h/2+26*Math.sin(t*1.3+j)*.5,w,h,r:30};glass(b,{tint:.60,blur:.85,lens:30,edge:28,r:30,shadow:.6});const T=t-20.92-j;view({...o,caret:null,sprites:[]},b.x+w/2-o.w/2,b.y,b,{s:z,casc:T*1.35},t);
   for(const q of o.sprites)img(q,{x:b.x+q.at[0]*z,y:b.y+q.at[1]*z,w:q.w*z,h:q.h*z},{clip:b,casc:T*1.35,row:[q.at[1]/o.h,q.h/o.h,46/q.h]})});E.tilt();
 TOOLS.forEach(([s,n],j)=>{const d=j-x;if(plain||Math.abs(d)>1.2)return;const T=text(s,186*(s.length>9?.84:1),{weight:800,track:TRACK}),k=sp(t-21-j,14,.7);img(T,{x:96-T.pad+d*1250,y:420+(1-k)*60},{screen:1,a:clamp(1.25-Math.abs(d)*1.6)})});
 const o=TOOLS[i],n=v(o[1]),z=Math.min(1.42,900/n.h,900/n.w),nx=TOOLS[Math.min(6,i+1)][2],f=ss(.35,.85,t-21-i),X=1330-n.w*z/2+(26+33.5*mix(o[2],i<6?nx:o[2],f)*(n.w/456>1.2?1.52:1))*z,yy=540+n.h*z/2-24*z;cursor(X+2,yy+2,1,t,2.6);burst(X+4,yy+4,t-21-i,[.62,.88,1],1.1)}
// ---------- 28  A message
function letter(t){back(t,'sunset',{dim:.84});rise([['A',28],['message.',28.1]],t,28.72,{size:250});rise([['Answered.',28.8]],t,29.2,{size:250});orbs(t-28,[[210,860,150,90,-40],[1700,210,120,-60,30]])}
function reply(t){const c=t>30.55,z=slow(t,29.25,2.25,.014);shot(z,1172,B-(c?44*(1-settle(t,30.6,5)):0),plain?960:1090,870);flood(t,[['candy',0],['sky',33.22]],1500,600,{dim:.86});bar(t);rise([['Messages',29.45],['get',29.55],['their',29.62],['own',29.69],['pill.',29.76]],t,30.7,{size:118,y:250});rise([['Reply',31],['right',31.1],['there.',31.2]],t,33,{size:170,y:230});
 const px=track([[0,1500],[29.9,1339,8,1],[30.9,1420,6,1],[32.75,1466,9,1]])(t),py=track([[0,900],[29.9,1052,8,1],[30.9,980,6,1],[32.75,1036,9,1]])(t),q=at(px,py);cursor(...q,ss(29.8,30,t)*(1-ss(33.45,33.65,t)),t,2.6);burst(q[0]+3,q[1]+3,t-30.55);burst(q[0]+3,q[1]+3,t-33.2);plane(t,at(1466,1032))}
const path=(u,p)=>{const x=mix(p[0],2250,Math.pow(u,1.35)),y=p[1]-1050*Math.sin(u*1.9)*(1-.28*u);return[x,y]};
function plane(t,p){const d=t-33.24;if(d<0||d>1)return;const u=d/.95;for(let i=1;i<16;i++){const q=u-i*.02;if(q<0)break;const [x,y]=path(q,p),r=9*(1-i/16)+1;rect({x:x-r,y:y-r,w:2*r,h:2*r,r},{screen:1,col:[1,1,1,.8*(1-i/16)]})}const [x,y]=path(u,p),[x2,y2]=path(u+.01,p),s=mix(60,150,ss(0,.4,u));img(A.plane,{x:x-s/2,y:y-s/2,w:s,h:s},{screen:1,ang:Math.atan2(y2-y,x2-x)+.45})}
function sent(t){back(t,'sky',{dim:.88});say('Sent.',t,34,35.02,{size:420,from:1.2});const d=t-34;for(let i=0;i<26;i++){const g=i*2.4,r=(260+90*(i%4))+520*(1-Math.exp(-4*d)),s=14+10*(i%3),c=HUE[i%6];rect({x:960+Math.cos(g)*r*1.35-s,y:540+Math.sin(g)*r*.8-s/2+150*d*d,w:2*s,h:s,r:s/2},{screen:1,ang:g+d*3*(i%2?1:-1),col:[...c,1],a:clamp(d/.05)*(1-ss(.55,.98,d))})}}
// ---------- 35  Ask
function anything(t){back(t,'grape',{dim:.84});rise([['Ask',35],['it',35.1],['anything.',35.2,['#ffd86b','#ff8fb8','#8fe9ff']]],t,35.85,{size:240});orbs(t-35,[[1660,220,150,-130,30],[260,870,110,150,-40]])}
const QZ=1.9;
function ask_(t,i){const a=QT[i];shot(slow(t,a,QZ,.02),plain?462:500,B,960,1020);back(t,['ocean','berry','aurora'][i],{dim:.84});bar(t);const {s,t:L}=TM.type[QN[i]];let n=0;while(n<L.length&&t>=L[n])n++;const known=i==2&&t>41.85,now=known?'find-question':n?`find:${s.slice(0,n)}`:null,hk=track([[0,i==2?368:368],[41.85,416,19,.9]])(t),up=n?sp(t-L[0],16,.8):0,b={x:60,y:1021-hk*up,w:800,h:hk*up,r:26};if(up<.02)return;E.snap();glass(b,{tint:.58,blur:.8,lens:24,edge:22,r:26,a:clamp(up*3)});if(now)view(U[now],b.x,b.y,b,{a:(known?ss(41.85,42,t):1)*ss(.4,.9,up)},.9)}
function answer(s,t,a,p,size,z){back(t,p,{dim:.86});if(plain)return;E.counter(s,960,540-size*.68,size,t+.06,a,1e9,{font:{weight:800,track:-.05,color:'#fff'},w:16,step:.022});const d=t-a;for(let i=0;i<3;i++){const r=1300*Math.pow(clamp((d-i*.07)/.8),.7);rect({x:960-r,y:540-r,w:2*r,h:2*r,r},{screen:1,line:26*(1-clamp(d/.8))+1,col:[1,1,1,.35],a:1-clamp(d/.75)})}}
// ---------- 43  A song that does not exist
const SONG=[[['Lights','come','on'],['across','the','water']],[['Every','window'],['holds','a','star']],[['All','the','quiet','hours'],['keep','us','warm']],[['Morning','finds','us'],['where','we','are']]];
export const SING=[46.6,48.1,49.6,51.1];
function lyrics(t,x,y,b,a){let yy=y+190-track([[0,0],...SING.slice(1).map((s,i)=>[s-.12,(i+1)*92,11,.9])])(t);const area={x:b.x+10,y:b.y+126,w:b.w-20,h:304,r:0};SONG.forEach((l,i)=>{const all=l.flat().length,len=1.2,on=t>=SING[i]-.1&&t<(SING[i+1]??99)-.1;let n=0;l.forEach((row,r)=>{let cx=x+27;row.forEach(w=>{const T=text(w,25,{weight:800,q:3});const s=SING[i]+n*len/all,k=clamp((t-s)/(len/all));const up=on?Math.sin(clamp((t-s)/.5)*Math.PI)*1.5:0;const near=1-ss(0,46,Math.max(area.y+20-(yy+r*33),yy+r*33+20-(area.y+area.h)));
   img(T,{x:cx-T.pad,y:yy+r*33-up},{a:a*near*(on?1:.36),wipe:on?k*(T.w+16)-8:-1,wsoft:8,low:.36,clip:area,soft:on?0:.6});cx+=T.adv+6.6;n++})});yy+=92})}
function words(t){flood(t,[['berry',0],['sunset',43.5],['lime',44],['aurora',44.5]],960,540,{dim:.86,v:3.4});[['Every',43],['word,',43.5],['in',44],['time.',44.5]].forEach(([s,a])=>say(s,t,a,a+.5,{size:480,from:1.10}))}
function dance(t){const l=heard(t),a=ss(45,45.6,t)*(1-ss(51.7,52,t)),n=46,w=1920/n;for(let i=0;i<n;i++){const j=Math.abs(i-n/2+.5)/(n/2)*22,k=Math.floor(j),v=mix(l[1+k],l[Math.min(23,k+2)],j-k),h=(24+380*v)*ss(0,.6,t-45-Math.abs(i-n/2)*.01),c=HUE[Math.floor(i/n*6)],d=HUE[Math.min(5,Math.floor(i/n*6)+1)],f=i/n*6%1,m=c.map((q,z)=>mix(q,d[z],f)*.55+.45);rect({x:i*w+7,y:1090-h,w:w-14,h:h+20,r:(w-14)/2},{screen:1,a,col:[...m,.62],col2:[...m,.05]})}}
function player(t){shot(slow(t,45,1.42,.02),960,B,960,1012);back(t,'aurora',{dim:.72});dance(t);E.turn(-.15*settle(t,45,1.6));bar(t);E.tilt();const p=at(980,1050);cursor(p[0],p[1]-20,ss(45,45.1,t)*(1-ss(45.4,45.6,t)),t);burst(p[0],p[1]-20,t-45,[1,1,1],1.3)}
function close_(t){const b=pill(t);shot(slow(t,48.5,3.05,.016),960,b.y+288,960,540);back(t,'aurora',{dim:.62});dance(t);E.turn(.09*settle(t,48.5,.8));bar(t);E.tilt()}
// ---------- 52  Glass, and it gets quiet
function lens(t){shot(1,960,540,960,540);const z=1+.012*(t-52);flood(t,[['ocean',0],['sky',52],['grape',55.4]],960,430,{dim:.94,zoom:z,v:.62});say('Liquid glass.',t,52,58.75,{size:300,y:430,from:1.05,drift:.010,calm:1});if(plain){const T=text('Liquid glass.',300,{weight:800,track:TRACK});img(T,{x:960-T.w/2,y:226},{screen:1})}
 const S=[[0,0],[53.1,.92,3.6,1],[55.6,.10,3.6,1]],tint=track(S)(t),k=(t-52.2)/6.6,x=960+620*Math.cos(Math.PI*(1-k)),y=432+30*Math.sin(t*1.1),pop=1-settle(t,52.4,6),out=ss(58.55,58.85,t);E.snap();const w=450*mix(.7,1,pop)*(1+out*.3),h=w;
 glass({x:x-w/2,y:y-h/2,w,h,r:h/2},{a:clamp((t-52.4)/.3)*(1-out),tint:tint*.70,blur:tint*.74,lens:150,edge:150,rim:1,glow:1.5,sat:1.25,shadow:.5});[[330,790,96,2],[1610,150,72,4],[1700,820,120,1]].forEach(([a,b,r,q])=>{const X=a+22*Math.sin(t*.8+q),Yy=b+26*Math.cos(t*.7+q);glass({x:X-r,y:Yy-r,w:2*r,h:2*r,r},{a:ss(52.3+q*.15,53+q*.15,t)*(1-out),tint:tint*.5,blur:tint*.7,lens:r*.7,edge:r*.85,glow:1.5,shadow:.4})});
 const s=ss(52.6,53,t)*(1-out),sw=680,sb={x:960-sw/2,y:850,w:sw,h:88,r:44};glass(sb,{a:s,tint:.36,blur:.6,lens:18,edge:22});rect({x:800,y:890,w:320,h:8,r:4},{col:[1,1,1,.3],a:s});rect({x:800,y:890,w:320*tint,h:8,r:4},{a:s});const kx=800+320*tint,kr=19*(1+.16*ss(52.95,53.05,t)*(1-ss(57,57.3,t)));rect({x:kx-kr,y:894-kr,w:2*kr,h:2*kr,r:kr},{a:s});
 const c=text('Clear',28,{weight:650}),d=text('Tinted',28,{weight:650});img(c,{x:960-sw/2+38,y:875},{a:s});img(d,{x:960+sw/2-38-d.w,y:875},{a:s});const ap=sp(t-52.45,6,1);cursor(mix(1250,kx,ap),mix(1050,900,ap),ss(52.4,52.6,t)*(1-ss(57,57.3,t)),t);burst(kx,896,t-52.95)}
// ---------- 59  Not only the bar
function everywhere(t){back(t,'candy',{dim:.86});rise([['And',59],['now,',59.1]],t,59.45,{size:300});rise([['everywhere.',59.5]],t,59.95,{size:300});orbs(t-59,[[180,190,130,170,20],[1730,880,160,-190,-30]])}
const FW=1420,FX=250,FY=130;
const kBtn=(x,y,z,a,hot,red)=>{const c=red>0?[mix(1,.93,red),mix(1,.25,red),mix(1,.24,red)]:[1,1,1];rect({x:x-12*z,y:y-12*z,w:24*z,h:24*z,r:12*z},{col:[...c,mix(mix(.17,.32,hot),1,red)],a})};
function buttons(b,z,a,hover,red){const q=[108,62,16+0].map(d=>b.x+b.w-(d+10)*z),y=b.y+24*z;q.forEach((x,i)=>kBtn(x,y,z,a,i==hover?1:0,i==2?red:0));const L=1.35*z,c={col:[1,1,1,1],a};rect({x:q[0]-5*z,y:y-L/2,w:10*z,h:L,r:L/2},c);rect({x:q[1]-5*z,y:y-5*z,w:10*z,h:10*z,r:2.6*z},{...c,line:L});for(const g of [1,-1])rect({x:q[2]-6*z,y:y-L/2,w:12*z,h:L,r:L/2},{...c,ang:g*Math.PI/4});return q.map(x=>[x,y])}
function folder(t){const o=win.files,z=FW/o.w,h=FW*o.h/o.w,mac=sp(t-66,7,1),gone=t>67.25?Math.pow(clamp((t-67.25)/.32),2):0;
 const p=t<66?[slow(t,60,1.02,.012)*(1+.25*sp(t-62.7,4,1)*(1-0)),mix(960,1010,sp(t-62.7,4,1)),mix(540,600,sp(t-62.7,4,1))]:[mix(1.3,6.6,mac)*(1-0),mix(1010,FX+FW-62*z,mac),mix(600,FY+24*z,mac)];shot(p[0],p[1],p[2],960,t<66?540:mix(540,600,mac));
 flood(t,[['candy',0],['ocean',60],['grape',64.52],['sunset',67.27]],t<64?960:1000,t<64?1000:600,{dim:.88});E.turn(mix(.22,-.04,ss(59.6,62.2,t))*(1-ss(62.3,63,t)),-.03*(1-ss(62.3,63,t)));E.snap();
 const g=1-gone*.18,b={x:FX+FW*(1-g)/2,y:FY+h*(1-g)/2,w:FW*g,h:h*g,r:18},a=1-gone;glass(b,{a,r:18,tint:.40,blur:.66,lens:46,edge:30,rim:1,glow:1.4,sat:1.3,shadow:.55});img(o,{x:b.x,y:b.y,w:b.w,h:b.h},{a,casc:(t-60)*1.35,row:[0,1.1,.10],clip:b});
 const hot=t<66.35?-1:t<66.62?0:t<66.9?1:2,red=ss(66.86,66.98,t),q=buttons(b,z*g,a*ss(60.2,60.5,t),hot,red);
 // A right click on a picture
 const mx=FX+800*z,my=FY+352*z,m=v('menu-file'),mz=1.12;if(t>62.5&&t<64.9){const k=sp(t-62.52,17,.66),e=ss(64.56,64.74,t),w=m.w*mz,mh=m.h*mz,c={x:mx,y:my-mh*.42*0-150,w:w*mix(.35,1,Math.min(1.04,k)),h:mh*mix(.2,1,Math.min(1.04,k)),r:22};E.snap();glass(c,{a:clamp((t-62.52)/.1)*(1-e),tint:.60,blur:.85,lens:22,edge:20,r:22});
  const hv=ss(64.12,64.26,t),dn=t>64.44&&t<64.6;if(hv>0)rect({x:c.x+(89-21)*mz,y:c.y+(31-21)*mz,w:42*mz,h:42*mz,r:21*mz},{col:[.30,.76,1,dn?1:.75],a:hv*(1-e)});const row=t<63.3?-1:t<63.55?104:t<63.8?140:t<64.05?71:-1;if(row>0)rect({x:c.x+8*mz,y:c.y+(row-2)*mz,w:(m.w-16)*mz,h:34*mz,r:10*mz},{col:[1,1,1,.14],a:1-e});
  img(m,{x:c.x,y:c.y,w,h:mh},{a:1-e,clip:c,casc:(t-62.5)*1.7});for(const s of m.sprites)img(s,{x:c.x+s.at[0]*mz,y:c.y+s.at[1]*mz,w:s.w*mz,h:s.h*mz},{a:(1-e)*ss(62.6,62.8,t),clip:c})}
 if(t>64.6&&t<67.3){const w=v('work'),k=sp(t-64.62,14,.68),wz=1.35,e=ss(65.95,66.3,t),c={x:1010-w.w*wz/2,y:600-w.h*wz/2+(1-k)*90,w:w.w*wz,h:w.h*wz,r:30};E.snap();glass(c,{a:clamp((t-64.62)/.12)*(1-e),tint:.60,blur:.85,lens:26,edge:24,r:30});view({...w,caret:null},c.x+c.w/2-w.w/2,c.y,c,{s:wz,a:clamp((t-64.62)/.15)*(1-e)},.9);
  const s=(65.2-t);rect({x:c.x+22*wz+146*wz*clamp((t-64.7)/1.1)%1,y:0,w:0,h:0},{a:0})}
 E.tilt();
 const X=track([[0,1250],[61.7,mx-4,6,1],[63.05,mx+120,8,1],[64.0,mx+93*mz,9,1],[66,q[0][0]+3,9,1],[66.55,q[1][0]+3,15,1],[66.85,q[2][0]+3,15,1]])(t),Yc=track([[0,900],[61.7,my,6,1],[63.05,my-20,8,1],[63.35,my+10,9,1],[63.75,my-60,9,1],[64.0,my-150+36*mz,9,1],[66,q[0][1]+4,9,1]])(t),c=at(X,Yc);cursor(...c,ss(61.6,61.8,t)*(1-ss(67.5,67.7,t)),t,mix(2.4,3.6,mac));burst(c[0]+2,c[1]+2,t-62.5,[1,1,1],1.2);burst(c[0]+2,c[1]+2,t-64.5,[.62,.88,1],1.2);burst(c[0]+2,c[1]+2,t-67.25,[1,.5,.45],2.4);
 const dk=ss(62.5,62.7,t)*(1-ss(65.8,66,t));if(dk>0&&!plain)rect({x:0,y:640,w:W,h:440},{screen:1,col:[0,0,0,0],col2:[.02,.01,.08,.86],a:dk});
 say('File Explorer.',t,60.2,62.3,{size:92,y:66,drift:.004,from:1.04,out:1});say('Right-click.',t,62.55,64.4,{size:150,left:90,y:920,drift:.004,out:1});say('Copying.',t,64.7,65.95,{size:150,left:90,y:920,drift:.004,out:1});say('Every last button.',t,66.25,67.95,{size:170,y:250,drift:.006,out:1})}
// ---------- 68  Windows
const DECK=['photos','doc','chart','code','map'],TILE={x:300,y:212,w:1320,h:780};
const shade=(b,a)=>{for(let i=0;i<4;i++)rect({x:b.x-6*i,y:b.y+10-4*i,w:b.w+12*i,h:b.h+10*i,r:b.r+8*i},{col:[0,0,0,.09],a,screen:1})};
function pane(k,b,a=1,dark=0,r=14){const o=win[k],s=Math.max(b.w/o.w,b.h/o.h);shade({...b,r},a);img(o,{x:b.x,y:b.y,w:o.w*s,h:o.h*s},{a,clip:{...b,r},mul:[1-dark,1-dark,1-dark],screen:1});rect(b,{r,line:1.3,col:[1,1,1,.22],a,screen:1})}
let DP;function deck(t){const D=68;
 shot(slow(t,D,1,.006),960,540,960,540);flood(t,[['sunset',0],['berry',D],['sky',71.5]],960,560,{dim:.84});E.log.list.push(0,0,0,0);
 rise([['Alt',D],['+',D+.06],['Tab.',D+.12]],t,71.2,{size:132,y:128});rise([['Room',71.5],['for',71.6],['everything.',71.7]],t,74.8,{size:132,y:118});
 DP??=track([[0,0],[68.5,1,22,.72],[69,2,22,.72],[69.5,3,22,.72],[70,4,22,.72],[70.5,3,22,.72]]);const p=DP(t),open=sp(t-D+.02,15,.74),T=TILE,lean=clamp((DP(t+.01)-DP(t-.01))/.02*.024,-.18,.18)+.2*Math.exp(-2.2*(t-D))*Math.cos(2*(t-D));E.turn(lean,(1-open)*.14);
 const go=sp(t-71.5,12,.78),n3=sp(t-72.5,13,.78),n4=sp(t-73.5,13,.78),half=T.w/2,q=T.h/2;const L={code:{x:T.x,y:T.y,w:half,h:T.h},doc:{x:T.x+half,y:T.y,w:half,h:T.h-q*n3},chart:{x:T.x+half+(1-n3)*half*1.6,y:T.y+q,w:half-half/2*n4,h:q},photos:{x:T.x+half*1.5+(1-n4)*half*1.6,y:T.y+q,w:half/2,h:q}};
 const order=DECK.map((k,i)=>({k,i,d:i-p})).sort((a,b)=>Math.abs(b.d)-Math.abs(a.d));if(t>71.5)order.sort((a,b)=>(a.k=='map'?-1:0)-(b.k=='map'?-1:0));
 for(const {k,d} of order){const m=Math.abs(d),s=Math.pow(.8,Math.min(m,1))*Math.pow(.86,Math.max(0,m-1)),w=960*s*mix(.8,1,open),h=600*s*mix(.8,1,open),off=Math.sign(d)*(Math.min(m,1)*430+Math.max(0,m-1)*190)*open,c={x:960+off-w/2,y:566-h/2,w,h},l=L[k],late=k=='chart'?ss(72.45,72.6,t):k=='photos'?ss(73.45,73.6,t):1;
  if(t<71.5)pane(k,c,clamp(3.4-m),Math.min(.5,m*.32),16);
  else if(!l||k=='chart'||k=='photos'){const f=1-ss(0,.2,t-71.5);if(f>0)pane(k,c,f,Math.min(.5,m*.32),16);if(l&&late)pane(k,l,late,0,3)}
  else pane(k,{x:mix(c.x,l.x,go),y:mix(c.y,l.y,go),w:mix(c.w,l.w,go),h:mix(c.h,l.h,go)},1,Math.min(.5,m*.32)*(1-clamp(go)),mix(16,3,clamp(go)))}
 E.tilt();E.snap();if(t<71.7){const f=ss(68.2,68.4,t)*(1-ss(71.45,71.6,t)),i=clamp(Math.round(p),0,4),nm=text(win.names[DECK[i]],28,{weight:650}),w=nm.adv+64;glass({x:960-w/2,y:905,w,h:56,r:28},{a:f,tint:.5});img(nm,{x:960-nm.w/2,y:914},{a:f});DECK.forEach((k,j)=>{const n=clamp(1-Math.abs(p-j));rect({x:960-60+j*22+(5-n*11)*.5,y:990,w:12+n*10,h:12,r:6},{a:f*mix(.4,1,n)})});
  // The two keys that do it
  [['Alt',1490,150,[68.02,71.4]],['Tab',1660,170,null]].forEach(([s,x,w,hold])=>{let d=9;if(hold)d=t>hold[0]&&t<hold[1]?0:9;else for(const k of TM.tab)if(t>k-.05)d=Math.min(d,Math.max(0,t-k));const n=d<.06?1:Math.exp(-(d-.06)*14),c=hold?[.36,.7,1]:[1,.72,.3],a=f,y=884+n*9;rect({x,y:896,w,h:92,r:22},{col:[0,0,0,.4],a});rect({x,y,w,h:92,r:22},{col:[mix(.95,c[0],n),mix(.95,c[1],n),mix(1,c[2],n),1],col2:[mix(.80,c[0]*.85,n),mix(.82,c[1]*.85,n),mix(.92,c[2],n),1],a});const T=text(s,34,{weight:700,color:'#1a1440'});img(T,{x:x+w/2-T.w/2,y:y+46-T.h/2},{a})})}}
// ---------- 75  All of it
const GRID=[ // name, view, x, y, w, h, colours, first beat
 ['Quick settings','quick',0,0,430,680,'sky'],['Weather','weather',450,0,560,420,'ocean'],['Screenshots','sketch',1030,0,820,560,'grape'],['AI limits','widget-ai',1870,0,560,460,'sunset'],['Clipboard','clips',2450,0,750,560,'candy'],
 ['Bluetooth','bluetooth',450,440,560,520,'aurora'],['','',1030,580,820,420,'night'],['Mail','tool-mail-list',1870,480,560,520,'berry'],['Task manager','tool-tasks-numbers',2450,580,750,760,'sky'],
 ['Calls','call',0,700,430,640,'berry'],['Start','start',450,980,560,680,'candy'],['17 looks','settings-look',1030,1020,820,640,'ocean'],['Unread','unread',1870,1020,560,640,'lime'],['Volume for each app','mixer',0,1360,430,300,'lime'],['16 languages','',2450,1360,750,300,'grape']];
const GC=[[.18,.48,1],[0,.66,.86],[.52,.26,1],[1,.45,.18],[1,.24,.50],[0,.70,.55],[.10,.07,.32],[.92,.14,.46],[.36,.40,1],[.72,.16,.86],[1,.40,.34],[.0,.55,.95],[.30,.72,.22],[.05,.70,.52],[.50,.22,.96]];
const POP=[6,2,11,3,7,1,8,10,5,12,4,9,0,13,14];
function bento(t){const u=t-75,k=ss(0,1,clamp(u/4.6)),z=mix(1.22,.585,1-Math.pow(1-k,1.6))*(1+.006*u),out=ss(81.55,82,t);back(t,'night',{dim:1.15});shot(z*(1+out*.35),mix(1290,1600,k),mix(860,830,k),960,540);E.turn(.16*(1-k)-.02,-.10*(1-k));E.snap();
 GRID.forEach(([s,n,x,y,w,h,pal],i)=>{const a=75+POP.indexOf(i)*.25,q=sp(t-a,12,.62),l=clamp((t-a)/.1);if(l<=0)return;const c=GC[i],g=mix(.55,1,q),b={x:x+w/2-w*g/2,y:y+h/2-h*g/2,w:w*g,h:h*g,r:44*g};rect(b,{col:[...c.map(v=>Math.min(1,v*1.12+.06)),1],col2:[...c.map(v=>v*.62),1],a:l});rect(b,{line:2.2,col:[1,1,1,.45],col2:[1,1,1,.05],a:l});
  if(i==6){const T=text('So much more.',98,{weight:800,track:TRACK}),e=sp(t-a-.2,12,.7);img(T,{x:x+w/2-T.w/2,y:y+h/2-T.h/2+(1-e)*70},{a:clamp((t-a-.2)/.1)});return}
  if(s=='16 languages'){const T=text('16 languages',84,{weight:800,track:TRACK});img(T,{x:x+44,y:y+36},{a:l});const L=text('Hello · Hola · 你好 · Ciao · Olá',34,{weight:600,color:'#ffffffd0',font:'Inter, "Segoe UI", "Microsoft YaHei UI"'});img(L,{x:x+46,y:y+176},{a:l});return}
  const T=text(s,s.length>12?38:46,{weight:750,track:-.03});img(T,{x:b.x+34,y:b.y+24},{a:l});const o=v(n),top=100,pw=w-60,oz=Math.min(pw/o.w,n=='sketch'?9:9),pb={x:x+30,y:y+top+(1-q)*60,w:pw,h:h-top+40,r:28},cl={x:b.x,y:b.y,w:b.w,h:b.h,r:b.r};const vis={x:pb.x,y:pb.y,w:pw,h:Math.min(o.h*oz,b.y+b.h-pb.y-(o.h*oz>h-top-30?0:0)),r:n=='x'?0:26};if(vis.h<4)return;rect({...vis},{col:[.07,.065,.10,.93],a:l});img(o,{x:pb.x,y:pb.y,w:o.w*oz,h:o.h*oz},{a:l,clip:vis});for(const r of o.sprites)if(r.at[1]*oz<vis.h)img(r,{x:pb.x+r.at[0]*oz,y:pb.y+r.at[1]*oz,w:r.w*oz,h:r.h*oz},{a:l,clip:vis})});E.tilt();if(out>0)rect({x:0,y:0,w:W,h:H},{screen:1,col:[1,1,1,1],a:out*.0})}
// ---------- 82  The name again, and thanks
function end_(t){flood(t,[['night',0],['sky',81.98],['grape',82.2],['night',82.5]],960,300,{dim:mix(.95,1.25,ss(82.5,83.4,t)),v:3});logo(t,82,960,235,100);if(!plain)E.title('MyShell',960,352,230,t,82.35,1e9,{center:1});rise([['Free.',84],['Open',84.5],['source.',84.56],['For',85],['Windows',85.06],['11.',85.12]],t,99,{size:62,y:655});
 const a=ss(86,86.5,t),w=1010,b={x:960-w/2,y:742+(1-sp(t-86,9,.8))*40,w,h:112,r:56};E.snap();glass(b,{a,tint:.30,blur:.6,lens:22,edge:26,rim:1,glow:1.4});const T=text('Built on Smooth',38,{weight:750,track:-.02}),S=text('by fursonek and contributors. Thank you.',31,{weight:500,track:-.01,color:'#ffffffe0'}),x=960-(T.adv+18+S.adv)/2;img(T,{x:x-T.pad,y:b.y+56-T.h/2},{a});img(S,{x:x+T.adv+18-S.pad,y:b.y+57-S.h/2},{a});
 say('cssurajhegde13-stack.github.io/myshell',t,87.5,99,{size:36,y:922,weight:600,track:-.01,color:['#9be3ff','#ffb3dc'],calm:1,from:1,drift:0});say('An early version. The panels are real, with made-up data. The scenes are staged.',t,88,99,{size:22,y:1012,weight:500,track:0,color:'#ffffffa8',calm:1,from:1,drift:0})}
// ---------- One after the other
const SHOTS=[[0,open_],[4,name_],[8,built],[11,walk],[13,states],[19,home],[21,tools],[28,letter],[29.25,reply],[34,sent],[35,anything],
 [36,t=>ask_(t,0)],[37.4,t=>answer('432',t,37.4,'sky',470,1)],[38.25,t=>ask_(t,1)],[39.6,t=>answer('8.04672 km',t,39.6,'candy',290,1)],[40.2,t=>ask_(t,2)],[42.35,t=>answer('330 metres',t,42.35,'lime',290,1)],
 [43,words],[45,player],[48.5,close_],[52,lens],[59,everywhere],[60,folder],[68,deck],[75,bento],[82,end_]];
function scene(t){E.begin(Math.round(t*60));let i=SHOTS.length-1;while(t<SHOTS[i][0]-1e-6)i--;SHOTS[i][1](t);E.tilt()}
export function draw(t,open=.0095){   // the shutter closes before the next picture, so nothing of the next shot gets into this one
 const L=E.log,go=(u,first)=>{L.list=[];scene(u);E.look(first);return L.list};let n=1;const a=go(t,1),b=go(t+open);let far=0;if(a.length!=b.length)far=40;else for(let i=0;i<a.length;i++){const d=Math.abs(a[i]-b[i]);if(d>far&&d<900)far=d}n=clamp(Math.ceil(far/1.15)+1,2,30);for(let i=1;i<n-1;i++)go(t+open*i/(n-1));
 E.end(1-ss(90.8,91.8,t),[0,0,99,0],.28);return n}
