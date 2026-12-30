import * as E from './engine.js';
import {make} from './windows.js';
const {W,H,mix,clamp,ss,sp,track,cam,glass,img,rect,text}=E;
// Without words, for the short clips on the page: then the camera also looks straight at things.
export const plain=typeof location!='undefined'&&/plain/.test(location.search);
const title=(s,...a)=>plain&&s!='Liquid glass'?0:E.title(s,...a);
export const LONG=121.5,SPEED=1.2; // seconds as they are written here, and how much faster they go by
const hero=typeof location!='undefined'&&/hero/.test(location.search);
const Y=1049,B=1072; // the middle and the foot of the bar
let U={},A={},win;
let BEAT;
// How loud the music is right now: the drum, and 24 parts from low to high.
const heard=t=>{const x=t/SPEED*60,i=Math.floor(x),f=x-i,a=BEAT[clamp(i,0,BEAT.length-1)],b=BEAT[clamp(i+1,0,BEAT.length-1)];return a.map((v,n)=>mix(v,b[n],f))};
export async function ready(){
 BEAT=await (await fetch('beat.json')).json();
 const f=new FontFace('Inter','url(Inter.ttf)',{weight:'100 900'});document.fonts.add(await f.load());
 const k={bar:3,pills:3,pages:2,tools:2,more:2,reply:2,find0:2,find1:2,find2:2,ask0:3,ask1:3,ask2:3};
 for(const [d,q] of Object.entries(k))Object.assign(U,await E.views(d,q));
 const pics=await Promise.all(['img104','img25','img30','img105','img33','img19','img21','img101'].map(n=>E.load(`art/web/${n}.jpg`)));
 win=make(pics);const c=document.createElement('canvas');c.width=60;c.height=84;const x=c.getContext('2d');x.scale(3,3);x.beginPath();[[1.5,1],[1.5,21],[6.3,16.6],[9.4,24],[13,22.4],[10,15.4],[16.6,15.2]].forEach((p,i)=>i?x.lineTo(...p):x.moveTo(...p));x.closePath();x.fillStyle='#fff';x.strokeStyle='#111';x.lineWidth=1.5;x.lineJoin='round';x.fill();x.stroke();A.cur={bmp:c,w:20,h:28};
}
// ---------- The pill and everything it grows into: when, what, how wide, how high, how round
const v=n=>U[n];
const typed=(p,s,t0,rate)=>t=>{const n=clamp(Math.floor((t-t0)*rate),0,s.length);return n?v(`${p}:${s.slice(0,n)}`):null};
const vol=t=>v('pill-volume:'+(0.20+.03*Math.round(clamp((t-20.7)/.95)*14)).toFixed(2));
const say='Yes, see you at noon!';
const KEY=[[7.2,'pill-music'],[20.5,vol],[22,'pill-light'],[23,'pill-timer:1112'],[24,'pill-next'],[25,'pill-call'],[26,'pill-download'],[27,'pill-code'],[28.2,'pill-music'],
 [30.5,'home'],[33.5,'tool-notes-open'],[35.5,'tool-calculator'],[37.5,'tool-clock'],[39.5,'tool-calendar'],[41.5,'tool-workspaces-open'],[43.6,'pill-music'],
 [45.5,'pill-reply'],[49.2,t=>typed('reply',say,50,11)(t)||v('reply')],[53.1,'pill-music'],[70.8,'tool-music'],[73.2,'tool-music-timed:1'],[79.4,'pill-music']].map(([t,n])=>{const f=typeof n=='string'?()=>v(n):n;return{t,f,n:typeof n=='string'?n:''}});
let PW,PH,PR;
const pill=t=>{if(!PW){const s=KEY.map(k=>k.f(k.t));PW=track([[0,s[0].w],...KEY.slice(1).map((k,i)=>[k.t,s[i+1].w,19,.8])]);PH=track([[0,s[0].h],...KEY.slice(1).map((k,i)=>[k.t,s[i+1].h,s[i+1].h>100||s[i].h>100?17:21,.8])]);PR=track([[0,s[0].r],...KEY.slice(1).map((k,i)=>[k.t,s[i+1].r,20,1])])}const w=PW(t),h=Math.max(30,PH(t));return{x:960-w/2,y:B-h,w,h,r:Math.min(PR(t),h/2)}};
function wave(o,x,y,t,a){if(!o.wave)return;const [X,Yy,w,h]=o.wave.at,c=o.wave.colour;for(let i=0;i<5;i++){const H=4+(h-4)*(.5+.5*Math.sin(t*(5.1+i*1.7)+i*2.1))*(.55+.45*Math.sin(t*2.3+i));const q=Math.max(4,H);rect({x:x+X+i*w/5,y:y+Yy+h/2-q/2,w:3,h:q,r:1.5},{col:[c[0],c[1],c[2],1],a})}}
function view(o,x,y,clip,op,t){const s=op.s??1,ox=op.ox??0.5;const at=(X,Yy)=>[x+(X-o.w*.5)*s+o.w*.5,y+Yy*s];const [bx,by]=at(0,0),c=op.casc!=null,row=(y,h)=>c?{row:[y/o.h,h/o.h,46/h]}:{};img(o,{x:bx,y:by,w:o.w*s,h:o.h*s},{...op,...row(0,o.h),clip});for(const q of o.sprites){const [sx,sy]=at(q.at[0],q.at[1]);img(q,{x:sx,y:sy,w:q.w*s,h:q.h*s},{...op,...row(q.at[1],q.h),clip})}wave(o,x,y,t,(op.a??1));if(o.caret&&t%1<.6)rect({x:x+o.caret[0],y:y+o.caret[1],w:2,h:o.caret[3],r:1},{col:[.3,.76,1],a:op.a})}
function pillDraw(t,a=1,bare){const b=pill(t);const deep=ss(60,300,b.h);
 KEY.forEach((k,i)=>{const u=(t-k.t)/.75;if(!i||u<=0||u>=1||b.h>100)return;for(const j of [0,1]){const e=(u-j*.16)*95;if(e>0)rect({x:b.x-e,y:b.y-e,w:b.w+2*e,h:b.h+2*e,r:b.r+e},{line:1.5-j*.6,col:[.62,.88,1],a:(1-u)*(1-u)*(.55-j*.2)*a})}});
 if(!bare)glass(b,{a,r:b.r,lens:mix(12,24,deep),edge:mix(13,22,deep),tint:mix(.46,.52,deep),blur:mix(.55,.72,deep)});
 KEY.forEach((k,i)=>{const n=KEY[i+1]?.t??1e9;if(t<k.t||t>n+.2)return;const o=k.f(t);const in_=i?clamp((t-k.t-.04)/.24):1,out=clamp((t-n)/.13);const al=in_*(1-out)*a;if(al<=0)return;const big=o.h>100;const q=i?sp(t-k.t,15,.9):1;
  view(o,b.x+b.w/2-o.w/2,big?b.y:b.y+b.h/2-o.h/2,b,{a:big&&i?(1-out)*a*clamp((t-k.t)/.08):al,soft:big?0:(1-in_)*3.5+out*3,s:big?1:mix(.88,1,q),...(big&&i&&k.n!='tool-music-timed:1'&&k.n?{casc:t-k.t-.03}:{})},t);if(k.n=='tool-music-timed:1')lyrics(t,b.x+b.w/2-o.w/2,b.y,b,al)});return b}
// ---------- The islands
const LEFT=['status','memory','cpu'],RIGHT=['apps','ai','disk','showdesktop'];
const QS=['18% of 2400','5 miles in km','how tall is the eiffel tower'],QT=[58.4,61.4,64.6],QR=[13,13,16],QE=[61,64.2,69.8];
const ask=t=>{for(let i=2;i>=0;i--)if(t>=QT[i]-.4&&t<QE[i]+.3){const n=clamp(Math.floor((t-QT[i])*QR[i]),0,QS[i].length);return v(`find-bar:${n?QS[i].slice(0,n):' '}/search`)}return v('find-bar: /search')};
export function mouse(t){return A.m?A.m(t):[0,0]}
function islands(t,p,fall){const list=[];let x=p.pw0;const go=(names,dir)=>{let e=dir<0?960-p.half-8:960+p.half+8;names.forEach((n,i)=>{const o=n=='search'?ask(t):U['bar/'+n];const k=sp(t-8.15-i*.13-(dir>0?.06:0),11.5,.7);const a=clamp((t-8.15-i*.13)/.25);const w=o.w,cx=dir<0?e-w/2:e+w/2;e+=dir*(w+8);if(a<=0)return;list.push({n,o,a,b:{x:mix(960,cx,k)-mix(40,w,Math.min(1,k))/2,y:Y-20,w:mix(40,w,Math.min(1.02,k)),h:40,r:20}})})};go([...LEFT,'search'],-1);go(RIGHT,1);
 for(const i of list)i.b.y+=fall;if(p.pour)E.drops([{...pill(t)},...list.map(i=>i.b)],p.pour,{lens:12,edge:13,tint:.46,blur:.55,a:p.a});
 for(const i of list){if(!p.pour)glass(i.b,{a:i.a,r:20,lens:11,edge:12,tint:.46,blur:.55});const X=i.b.x+i.b.w/2-i.o.w/2,ca=i.a*ss(.7,1,i.b.w/i.o.w);img(i.o,{x:X,y:i.b.y},{a:ca,clip:i.b});
  if(i.o.caret&&t%1<.6&&t>57)rect({x:X+i.o.caret[0],y:i.b.y+i.o.caret[1],w:2,h:i.o.caret[3],r:1},{col:[.3,.76,1],a:ca});
  const near=ss(15,15.35,t)*(1-ss(17.6,17.9,t));const [mx]=APPS(t);i.o.sprites.forEach((s,j)=>{const c=X+s.at[0]+s.w/2,d=(mx-c)/46;const g=near*Math.exp(-d*d);const z=1+.55*g;const hop=0;img(s,{x:c-s.w*z/2-near*18*clamp(d,-1,1)*Math.exp(-d*d*.5),y:i.b.y+s.at[1]+s.h-s.h*z-7*g-hop,w:s.w*z,h:s.h*z},{a:ca})})}}
const APPS=t=>[track([[0,1080],[15.1,1150,7,1],[15.9,1330,5,1],[16.9,1215,6,1]])(t),Y+4];
// ---------- Words of a song that does not exist
const SONG=[[['Lights','come','on'],['across','the','water']],[['Every','window'],['holds','a','star']],[['All','the','quiet','hours'],['keep','us','warm']],[['Morning','finds','us'],['where','we','are']]];
const SING=[73.9,75.4,76.9,78.3];
function lyrics(t,x,y,b,a){let yy=y+190-track([[0,0],...SING.slice(1).map((s,i)=>[s-.12,(i+1)*92,11,.9])])(t);const area={x:b.x+10,y:b.y+126,w:b.w-20,h:304,r:0};SONG.forEach((l,i)=>{const all=l.flat().length,len=1.25,on=t>=SING[i]-.1&&t<(SING[i+1]??99)-.1;let n=0;l.forEach((row,r)=>{let cx=x+27;row.forEach(w=>{const T=text(w,25,{weight:800,q:3});const s=SING[i]+n*len/all,k=clamp((t-s)/(len/all));const up=on?Math.sin(clamp((t-s)/.5)*Math.PI)*1.5:0;const near=1-ss(0,46,Math.max(area.y+20-(yy+r*33),yy+r*33+20-(area.y+area.h)));
   img(T,{x:cx-T.pad,y:yy+r*33-up},{a:a*near*(on?1:.36),wipe:on?k*(T.w+16)-8:-1,wsoft:8,low:.36,clip:area,soft:on?0:.6});cx+=T.adv+6.6;n++})});yy+=92})}
// ---------- The camera
const shot=(z,dx,dy,sx,sy)=>({x:dx-(sx-960)/z,y:dy-(sy-540)/z,z:Math.log(z)});
const CAM=[[0,shot(1,960,540,960,540)],[10.6,shot(2.35,420,Y,960,700),4.6],[12.8,shot(2.35,800,Y,960,700),2.6],[14.8,shot(2.9,1240,Y,960,700),4],[17.8,shot(3.1,960,Y,960,600),4.6],[29.75,shot(1.1,960,B,1330,1020),5],[43.8,shot(2.05,960,B,960,975),4.6],[56,shot(1.6,454,B,960,1045),4.4],[70.2,shot(1.36,960,B,560,1000),4.6],[79.8,shot(1,960,540,960,540),4.6]];
if(plain){const P={17.8:shot(3.1,960,Y,960,540),29.75:shot(1.08,960,B,960,1030),43.8:shot(2.3,960,B,960,800),56:shot(1.7,454,B,960,960),70.2:shot(1.45,960,B,960,1010)};if(hero){P[0]=shot(.9,960,B,960,1048);P[17.8]=shot(1.7,960,Y,960,880)}CAM.forEach(k=>P[k[0]]&&(k[1]=P[k[0]]))}
const CT=['x','y','z'].map(c=>track(CAM.map(k=>[k[0],k[1][c],k[2]??5,1])));
const PALS=[[0,'dusk'],[29.6,'sea'],[43.6,'ember'],[55.6,'violet'],[70,'forest'],[79.8,'sea'],[93.6,'ember'],[107.6,'night'],[113.4,'dusk']];
// A new colour spreads in a ring from where something happens, and bends the picture on its way.
const LAND=[7.3,...PALS.slice(1).map(p=>p[0])];
function ring(t){if(plain)return[0,0,99,0];const s=LAND.filter(x=>x<=t).pop();if(s==null||t-s>1.5)return[0,0,99,0];const u=t-s,[x,y]=s>79&&s<81||s<79?at(960,s>79?540:Y):[960,540];return[x/1080,y/1080,1.75*Math.pow(u,1.12),clamp(u/.12)*(1-ss(.35,1.35,u))]}
function pal(t){let i=PALS.length-1;while(t<PALS[i][0])i--;const R=ring(t);return{a:PALS[Math.max(0,i-1)][1],b:PALS[i][1],ring:R}}
// The scene swings a little when something big happens.
const SWING=[[29.75,.17],[33.5,-.045],[35.5,.045],[37.5,-.045],[39.5,.045],[41.5,-.045],[43.7,-.13],[56,.10],[70.2,-.15],[73.2,.04]];
const swing=t=>SWING.reduce((a,[s,v])=>t>s?a+v*Math.exp(-1.7*(t-s))*Math.sin(4.2*(t-s)):a,0);
function cursor(x,y,a,click,z=1){if(a<=0)return;const k=click>0&&click<.5?click/.5:-1;if(k>=0)rect({x:x-34*k,y:y-34*k,w:68*k,h:68*k,r:34*k},{line:3,a:(1-k)*.8,screen:1});const s=1.55*(click>-.1&&click<.12?.86:1);img(A.cur,{x,y,w:20*s,h:28*s},{a,screen:1})}
const at=(x,y)=>[(x-cam.x)*cam.z+960,(y-cam.y)*cam.z+540];
const label=(s,y,t,i,o,size=34)=>title(s,960,y,size,t,i,o,{center:1,step:.03,font:{weight:600,color:'#ffffffd9'}});
// ---------- One picture of the film
export function draw(t,open=.011){
 const L=E.log,go=(u,first)=>{L.list=[];scene(u);E.look(first);return L.list};let n=1;const a=go(t,1);
 if(open){const b=go(t+open);let far=0;if(a.length!=b.length)far=60;else for(let i=0;i<a.length;i++){const d=Math.abs(a[i]-b[i]);if(d>far&&d<900)far=d}n=clamp(Math.ceil(far/1.15)+1,2,30);for(let i=1;i<n-1;i++)go(t+open*i/(n-1))}
 const R=ring(t);E.end(ss(0,.7,t)*(1-ss(LONG-1.3,LONG-.2,t)),[R[0],R[1],R[2],R[3]*.030]);return n;
}
function scene(t){
 E.begin(Math.round(t*60));
 const dimK=track([[0,1],[8.2,.82,4,1],[17.8,.62,4,1],[30,.66,4,1],[79.8,1,4,1],[87.6,.95,4,1],[93.8,.5,4,1],[107.7,.42,4,1],[113.6,.8,4,1]])(t);
 const side=plain?[0,1,1,0]:t>29&&t<44.6?[120,900,mix(1,.42,ss(30,31,t)*(1-ss(43.4,44.2,t))),0]:t>69.5&&t<80.5?[1500,800,mix(1,.5,ss(70.2,71.2,t)*(1-ss(79.2,80.2,t))),0]:[0,1,1,0];
 cam.x=CT[0](t);cam.y=CT[1](t);cam.z=Math.exp(CT[2](t));if(!hero&&t>10){cam.x+=9*Math.sin(t*.62)/cam.z;cam.y+=4*Math.sin(t*.47)/cam.z}const z=cam.z,loud=heard(t);
 E.wall({...pal(t),wt:8+t*1.75,dim:dimK*(1+.14*loud[0]*(t>18&&t<30||t>94&&t<114?1:.4)),zoom:Math.pow(z,.45)*mix(1.18,1,ss(0,7,t)),pan:[(cam.x-960)/1080*.5,(cam.y-540)/1080*.35],side});
 if(t>70.3&&t<80)dance(t,loud);
 if(t<30)early(t);
 if(t>=7.42&&t<81){ // the bar
  const sw=swing(t);E.log.list.push(sw*560,0,0,0);E.turn(sw,-Math.abs(sw)*.35);E.snap();const fall=t>79.9?Math.pow(Math.max(0,t-79.9),2)*420:0;
  // An island makes room for the pill as it widens.
  const HW=track([[0,124],...KEY.slice(1).map(k=>[k.t,Math.min(k.f(k.t).w,500)/2,19,.8])])(t);
  const pa=ss(7.42,7.6,t)*(1-ss(79.9,80.5,t)),pour=t<10?46*(1-ss(8.7,9.9,t))+.05:0;islands(t,{half:HW,pour,a:pa},fall);if(fall<200)pillDraw(t,pa,pour);
  if(t>57.8&&t<70.8)search(t);
  E.tilt();
 }
 if(t>=8&&t<81)words(t);
 if(t>=80)late(t);
}
function early(t){
 if(t<8.6){title('Your desktop,',960,420,130,t,.9,3.35,{center:1});title('made of glass.',960,565,130,t,1.45,3.35,{center:1,font:{weight:700,color:'#ffffff'}});
  const big=title('MyShell',960,360,250,t,3.7,7.05,{center:1,font:{weight:800,track:-.05}});
  if(t>.3&&t<7.7){E.snap();
   // One drop of glass: others run into it, it rolls over the words with a tail behind it, and then falls and is the pill.
   const X=track([[0,960],[2.9,330,7,.9],[4.15,1600,2.1,1],[6.35,960,8.5,.9]]),Yy=track([[0,-260],[.25,262,7,.6],[2.9,520,7,.9],[6.7,Y,10,1]]),Wd=track([[0,150],[.5,200,14,.45],[2.9,350,10,.55],[6.7,U['pill-music'].w,14,.85]]),Hh=track([[0,190],[.5,200,16,.4],[2.9,350,10,.55],[6.7,46,14,1]]);
   const x=X(t),y=Yy(t),w=Wd(t),h=Hh(t),d=ss(6.75,7.25,t),l=[{x:x-w/2,y:y-h/2,w,h,r:Math.min(w,h)/2}];
   [[-120,180],[2060,120],[260,1180],[1700,1160],[960,-420],[2040,760]].forEach(([a,b],i)=>{const s=t-.45-i*.24;if(s<0)return;const k=sp(s,4.6,.9),q=(26+9*(i%3))*2*(1-.75*ss(.75,1,k)),c=Math.sin(k*Math.PI)*(i%2?90:-90);if(k<.995)l.push({x:mix(a,x,k)+c-q/2,y:mix(b,y,k)+c*.6-q/2,w:q,h:q})});
   for(let i=1;i<=6;i++){const s=t-i*.075,q=h*(.80-.115*i)*(1-d);if(t>2.9&&q>8)l.push({x:X(s)-q/2,y:Yy(s)-q/2+Math.sin(t*7+i)*7,w:q,h:q})}
   E.drops(l,Math.max(.05,70*(1-d)),{tint:mix(.02,.46,d),blur:mix(0,.55,d),lens:mix(105,12,d),edge:mix(105,13,d),sat:1.15,rim:1,glow:1.4,shadow:.5,a:1-ss(7.5,7.68,t)})}}
}
// The music, as light that rises from the foot of the picture.
function dance(t,l){const a=ss(70.6,71.4,t)*(1-ss(79.1,79.8,t)),n=46,w=1920/n;for(let i=0;i<n;i++){const j=Math.abs(i-n/2+.5)/(n/2)*22,k=Math.floor(j),v=mix(l[1+k],l[Math.min(23,k+2)],j-k),h=(24+330*v)*ss(0,.7,t-70.6-Math.abs(i-n/2)*.012);rect({x:i*w+7,y:1090-h,w:w-14,h:h+20,r:(w-14)/2},{screen:1,a,col:[.75,1,.86,.34],col2:[.35,.9,.72,.05]})}}
function words(t){
 title('One floating bar',960,330,118,t,8.3,10.55,{center:1});label('in place of the taskbar',478,t,8.9,10.55,44);
 label('The time, the weather, and how the computer is doing',250,t,11,14.5,46);label('Your apps, a touch closer',250,t,15,17.6,46);
 if(t>14.9&&t<18){const [x,y]=at(...APPS(t));cursor(x,y,ss(14.9,15.2,t)*(1-ss(17.5,17.8,t)),-9)}
 title('One pill.',960,190,112,t,18.2,29.7,{center:1});title('Whatever matters now.',960,318,64,t,18.9,29.7,{center:1,font:{weight:600,color:'#ffffffcc'}});
 [['Music',19.3,20.4],['Volume',20.6,21.9],['Brightness',22.1,22.9],['Timers',23.1,23.9],['What is next',24.1,24.9],['Calls',25.1,25.9],['Downloads',26.1,26.9],['Codes to sign in',27.1,28.1]].forEach(a=>label(a[0],735,t,a[1],a[2],42));
 // The list of what is inside
 if(t>30&&t<44.6&&!plain){title('It opens into',110,150,82,t,30.7,43.5);title('all of this.',110,243,82,t,30.95,43.5);
  const L=[['Home',30.5],['Notes',33.5],['Calculator',35.5],['Clock and alarms',37.5],['Calendar',39.5],['Workspaces',41.5]],pos=track([[0,0],...L.slice(1).map((l,i)=>[l[1],i+1,18,.8])])(t),a=ss(31.3,31.8,t)*(1-ss(43.4,43.7,t));
  rect({x:112,y:428+pos*76,w:6,h:44,r:3},{col:[.3,.76,1],a,screen:1});L.forEach((l,i)=>{const n=clamp(1-Math.abs(pos-i));const T=text(l[0],48,{weight:700});img(T,{x:138+n*10+(1-ss(31.2+i*.06,31.8+i*.06,t))*-40,y:417+i*76},{a:a*mix(.4,1,n),screen:1})})}
 // Answering
 title('Answer right there',960,110,104,t,44.4,55.5,{center:1});label('A message comes in, and the reply goes out. No app to open.',262,t,45.2,55.5,40);
 if(t>47&&t<54){const px=track([[0,1290],[47.2,1147,5,1],[49.7,1230,5,1],[52,1142,6,1],[53.1,1300,4,1]])(t),py=track([[0,900],[47.2,1042,5,1],[49.7,985,5,1],[52,1046,6,1],[53.1,960,4,1]])(t);const [x,y]=at(px,py);cursor(x,y,ss(47,47.4,t)*(1-ss(53.4,53.9,t)),t<51?t-49.1:t-53)}
 title('Ask it anything',960,70,120,t,56.4,58.9,{center:1});if(!plain){const F={center:1,font:{weight:800,track:-.03}};E.counter('432',960,58,178,t,59.32,60.95,F);E.counter('8.04672 km',960,58,178,t,62.45,64.15,F);E.counter('330 metres',960,40,170,t,66.8,69.7,F)}
 title('Every word,',1010,330,112,t,71.2,79.3);title('in time.',1010,452,112,t,71.5,79.3);title('Player, cover and lyrics that',1016,612,38,t,72.2,79.3,{step:.04,font:{weight:500,color:'#ffffffd0'}});title('follow the song as it is sung.',1016,662,38,t,72.4,79.3,{step:.04,font:{weight:500,color:'#ffffffd0'}});
}
function search(t){const on=ss(58.1,58.3,t)*(1-ss(69.9,70.1,t));const L=[];QS.forEach((q,i)=>L.push([QT[i],q,QR[i],QE[i]]));let i=2;while(i>0&&t<QT[i])i--;
 const n=clamp(Math.floor((t-QT[i])*QR[i]),0,QS[i].length);const known=t>66.75;const now=known?'find-question':n?`find:${QS[i].slice(0,n)}`:null;
 const hk=track([[0,200],[58.4,368,17,.8],[66.75,416,17,.8]])(t),w=mix(430,800,sp(t-58.35,17,.8)),a=clamp((t-58.35)/.15)*(1-ss(69.8,70,t));if(a<=0)return;
 const b={x:54,y:1021-hk,w,h:hk,r:26};b.x=60;glass(b,{a,tint:.52,blur:.72,lens:24,edge:22,r:26});const o=now?U[now]:i?U['find:'+QS[i-1]]:null;if(o)view(o,b.x,b.y,b,{a:a*(known?ss(66.75,66.95,t):1)*(n||!i?1:1-ss(0,.2,t-QE[i-1]))},0.9)}
// ---------- From the glass on there is no bar any more
const DECK=['photos','doc','chart','code','map'];
function card(k,b,a=1,dark=0,r=12){const o=win[k];const s=Math.max(b.w/o.w,b.h/o.h);const sh={...b,r};glassShadow(sh,a);img(o,{x:b.x,y:b.y,w:o.w*s,h:o.h*s},{a,clip:sh,mul:[1-dark,1-dark,1-dark],screen:1});rect(b,{r,line:1.2,col:[1,1,1,.16],a,screen:1})}
const glassShadow=(b,a)=>{for(let i=0;i<4;i++)rect({x:b.x-6*i,y:b.y+10-4*i,w:b.w+12*i,h:b.h+10*i,r:b.r+8*i},{col:[0,0,0,.09],a,screen:1})};
function late(t){cam.x=960;cam.y=540;cam.z=1;
 if(t<94.6){
  title('Liquid glass',960,330,230,t,80.4,87.4,{center:1,font:{weight:800,track:-.045}});
  const tint=track([[0,0],[83.2,1,2.6,1],[85.4,.22,3,1],[88,.5,4,1]])(t);const m=sp(t-87.8,8.5,.86);
  const x=mix(track([[0,300],[80.6,1560,1.25,1],[83.4,720,1.3,1],[85.6,1130,1.3,1]])(t),960,m),y=mix(500+22*Math.sin(t*1.3),600,m),w=mix(560,1240,m),h=mix(330,720,m),r=mix(165,14,clamp(m)),a=ss(80.3,80.7,t)*(1-ss(93.6,94,t)),pop=sp(t-80.4,13,.5);
  E.snap();const b={x:x-w*pop/2,y:y-h*pop/2+ss(93.5,94.1,t)*60,w:w*pop,h:h*pop,r};
  const l=[b];for(let i=0;i<7;i++){const g=t*(.55+.13*i)+i*1.9,R=1.12+.42*Math.sin(t*.9+i*2.3),q=(34+15*(i%4))*2*pop*(1-clamp(m*1.6));if(q>3)l.push({x:x+Math.cos(g)*w*.5*R-q/2,y:y+Math.sin(g)*h*(Math.sin(g)>0?.40:.62)*R-q/2,w:q,h:q})}
  E.drops(l,Math.max(.05,58*(1-m)),{a,tint:mix(tint*.72,.34,m),blur:mix(tint*.7,.6,m),lens:mix(135,46,m),edge:mix(130,30,m),rim:1,glow:1.4,sat:1.25,shadow:.5});
  if(m>.4){const c=win.files,q=ss(88.3,88.8,t)*a;img(c,{x:b.x+b.w/2-c.w/2,y:b.y},{a:clamp((t-88.05)/.15)*a,casc:t-88.05,row:[0,1.5,.12],clip:b})}
  // The slider
  const s=ss(81.4,81.8,t)*(1-ss(87.2,87.6,t)),sw=620,sb={x:960-sw/2,y:862,w:sw,h:76,r:38};glass(sb,{a:s,tint:.38,blur:.6,lens:18,edge:22});
  const kx=960-150+300*tint;rect({x:960-150,y:896,w:300,h:8,r:4},{col:[1,1,1,.28],a:s});rect({x:960-150,y:896,w:300*tint,h:8,r:4},{col:[.3,.76,1,1],a:s});rect({x:kx-15,y:885,w:30,h:30,r:15},{a:s});
  const c=text('Clear',26,{weight:600}),d=text('Tinted',26,{weight:600});img(c,{x:960-sw/2+32,y:882},{a:s});img(d,{x:960+sw/2-32-d.w,y:882},{a:s});
  title('As clear as you like',960,745,58,t,81.6,87.3,{center:1,font:{weight:650}});
  title('Even in File Explorer',960,78,92,t,88.4,93.5,{center:1});
 }
 if(t>93.8&&t<108.2)deck(t);
 if(t>107.8&&t<114.4)more(t);
 if(t>113.6)close(t);
}
const TILE={x:330,y:232,w:1260,h:760};
function deck(t){
 title('Alt + Tab, as a deck of cards',960,82,84,t,94.2,101.6,{center:1});
 title('Windows that share the screen',960,82,84,t,102.3,107.5,{center:1});
 const p=track([[0,0],[96,1,21,.78],[97.2,2,21,.78],[98.4,3,21,.78],[99.6,4,21,.78],[100.6,3,21,.78]])(t),open=sp(t-94.1,20,.62),a=ss(94,94.3,t)*(1-ss(107.5,108,t)),T=TILE;
 const P=track([[0,0],[96,1,21,.78],[97.2,2,21,.78],[98.4,3,21,.78],[99.6,4,21,.78],[100.6,3,21,.78]]),lean=clamp((P(t+.01)-P(t-.01))/.02*.022,-.16,.16)+.22*Math.exp(-2.2*Math.max(0,t-94))*Math.sin(3.2*Math.max(0,t-94));E.turn(lean,(1-open)*.12);
 // Where the windows go when they share: one, two, then in a spiral
 const go=sp(t-101.9,13,.82),n3=sp(t-103.2,14,.8),n4=sp(t-104.4,14,.8),g=0;
 const half=T.w/2,q=T.h/2;const L={code:{x:T.x,y:T.y,w:half,h:T.h},doc:{x:T.x+half,y:T.y,w:half,h:T.h-q*n3},chart:{x:T.x+half+(1-n3)*half*1.6,y:T.y+q,w:half-half/2*n4,h:q},photos:{x:T.x+half*1.5+(1-n4)*half*1.6,y:T.y+q,w:half/2,h:q}};
 const order=DECK.map((k,i)=>({k,i,d:i-p})).sort((a,b)=>Math.abs(b.d)-Math.abs(a.d));
 if(t>101.9){order.sort((a,b)=>(a.k=='map'?-1:0)-(b.k=='map'?-1:0));}
 for(const {k,i,d} of order){const m=Math.abs(d),s=Math.pow(.8,Math.min(m,1))*Math.pow(.86,Math.max(0,m-1)),w=960*s*mix(.86,1,open),h=600*s*mix(.86,1,open),off=Math.sign(d)*(Math.min(m,1)*430+Math.max(0,m-1)*190)*open;const c={x:960+off-w/2,y:566-h/2,w,h};const l=L[k];const late=k=='chart'?ss(103.1,103.3,t):k=='photos'?ss(104.3,104.5,t):1;
  if(t<101.9)card(k,c,a*clamp(3.4-m),Math.min(.66,m*.42),14);
  else if(!l||k=='chart'||k=='photos'){const f=1-ss(0,.25,t-101.9);if(f>0)card(k,c,a*f,Math.min(.66,m*.42),14);if(l&&late)card(k,l,a*late,0,2)}
  else{const e={x:mix(c.x,l.x,go),y:mix(c.y,l.y,go),w:mix(c.w,l.w,go),h:mix(c.h,l.h,go)};if(k!='doc'||t<103.2||1)card(k,e,a,Math.min(.66,m*.42)*(1-clamp(go)),mix(14,2,clamp(go)))}}
 E.tilt();E.snap();
 if(t<102.1){const f=ss(94.5,94.8,t)*(1-ss(101.7,102,t));const i=clamp(Math.round(p),0,4),nm=text(win.names[DECK[i]],28,{weight:650});const w=nm.adv+64;glass({x:960-w/2,y:905,w,h:56,r:28},{a:f,tint:.5});img(nm,{x:960-nm.w/2,y:914},{a:f});DECK.forEach((k,j)=>{const n=clamp(1-Math.abs(p-j));rect({x:960-5*11+j*22+ -n*0,y:990,w:12,h:12,r:6},{a:f*mix(.35,1,n)})})}
 else{// A message arrives and nothing moves
  const o=U['pill-music'],u=U['pill-reply'];const k=sp(t-105.3,19,.8),f=ss(102.6,102.9,t)*(1-ss(107.4,107.8,t));const w=mix(o.w,u.w,k)*1.25,h=mix(o.h,u.h,k)*1.25,b={x:960-w/2,y:962-h,w,h,r:Math.min(h/2,30)};glass(b,{a:f,tint:.55,lens:14,edge:15});const i=clamp((t-105.35)/.22);const sc=(v,al)=>{const X=960-v.w*1.25/2,Yy=b.y+h/2-v.h*1.25/2;img(v,{x:X,y:Yy,w:v.w*1.25,h:v.h*1.25},{a:al*f,clip:b});for(const s of v.sprites)img(s,{x:X+s.at[0]*1.25,y:Yy+s.at[1]*1.25,w:s.w*1.25,h:s.h*1.25},{a:al*f,clip:b})};sc(o,1-i);sc(u,i)}
}
const GRID=[[0,[['quick',1],['weather',1.02],['widget-ai',1]]],[420,[['clips',.86],['tool-tasks',1.02],['sketch',.5]]],[1130,[['sketch',.52],['settings-look',.74],['tool-mail-list',1.1]]],[1870,[['tool-downloads',1],['power',1.1],['call',1.1]]]];
function more(t){const a=ss(107.9,108.4,t)*(1-ss(113.5,114,t));const an=.0;
 // A wall of panels, seen from the side
 const px=-.00030,py=.00004;E.tilt([1,.10,110,-.10,1,60,px,py,1.05]);cam.z=mix(1.5,.93,sp(t-107.85,2.6,1));cam.x=960;cam.y=540;E.snap();
 GRID.forEach(([x,l],c)=>{const dir=c%2?1:-1;let y=-260+dir*((t-107.8)*105)-(c%2?300:0);const k=sp(t-108-c*.09,9,.85);l.forEach(([n,s])=>{const o=U[n],w=o.w*s,h=o.h*s;const b={x:x-120,y:y+(1-k)*700*(dir),w,h,r:24*Math.min(1,s+.2)};glass(b,{a:a*clamp(k*2),tint:.55,blur:.7,lens:20,edge:18});img(o,{x:b.x,y:b.y,w,h},{a:a*clamp(k*2),clip:b});for(const q of o.sprites)img(q,{x:b.x+q.at[0]*s,y:b.y+q.at[1]*s,w:q.w*s,h:q.h*s},{a,clip:b});y+=h+26})});
 E.tilt();cam.z=1;
 rect({x:0,y:0,w:1920,h:560},{a:a*ss(108.2,108.8,t),screen:1,col:[0,0,.02,.25],col2:[0,0,.02,.62]});rect({x:0,y:560,w:1920,h:520},{a:a*ss(108.2,108.8,t),screen:1,col:[0,0,.02,.62],col2:[0,0,.02,.25]});
 const L=['Task manager','Screenshots','Clipboard','Mail','AI limits','17 looks'];
 title('And a lot more',960,420,150,t,108.3,113.4,{center:1});const i=Math.min(L.length-1,Math.floor(Math.max(0,t-109)/.7));L.forEach((s,j)=>label(s,610,t,109+j*.7,j<L.length-1?109+(j+1)*.7-.12:113.4,58));
}
function close(t){const a=ss(113.9,114.4,t);
 const s=sp(t-114.1,12,.6),cx=960,cy=372;const q=96;const C=[[.36,.82,1],[.62,.90,1],[.18,.62,.95],[.45,.76,1]];
 E.snap();for(let i=0;i<4;i++){const k=sp(t-114.35-i*.09,11,.55),X=cx+(i%2?1:-1)*(q/2+9),Yy=cy+(i>1?1:-1)*(q/2+9),l=[{x:X-q*k/2,y:Yy-q*k/2,w:q*k,h:q*k,r:28*k}];for(let j=0;j<4;j++){const e=sp(t-113.75-i*.09-j*.11,5.2,.95);if(e<=0||e>.99)continue;const g=(i*4+j)*2.4+(1-e)*2.6,R=(1-e)*1150,z=(20+8*(j%3))*2*(1-.7*ss(.8,1,e));l.push({x:X+Math.cos(g)*R-z/2,y:Yy+Math.sin(g)*R*.8-z/2,w:z,h:z})}if(l[0].w<2)l.shift();E.drops(l,46*(1-ss(115,115.8,t))+.05,{a:1,tint:.62,tc:C[i],blur:.3,lens:30,edge:26,rim:1,glow:1.6,shadow:.5})}
 title('MyShell',960,500,170,t,114.75,1e9,{center:1,font:{weight:800,track:-.045}});
 {const u=(t-115.9)/1.3;if(u>0&&u<1){E.snap();const x=mix(480,1440,ss(0,1,u));glass({x:x-62,y:478,w:124,h:270,r:62},{a:Math.sin(Math.PI*u)**.5,tint:0,blur:0,lens:70,edge:62,rim:1,glow:1.6,shadow:.25})}}
 label('Free and open source, for Windows 11',735,t,115.4,1e9,46);
 title('An early version. Built on Smooth by fursonek and contributors.',960,960,26,t,116.6,1e9,{center:1,step:.02,font:{weight:500,color:'#ffffffb0'}});
}
