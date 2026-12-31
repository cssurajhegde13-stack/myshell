// The short film about what is new: 20 seconds, 120 beats a minute. Helpers as in film.js of the long one.
import * as E from './engine.js';
const {W,H,mix,clamp,ss,sp,track,cam,glass,img,rect,text}=E;
export const SPEED=1;
const plain=typeof location!='undefined'&&/plain/.test(location.search);let U={},A={},TM;
export async function ready(){
 TM=await (await fetch('times-news.json')).json();
 for(const [n,u,o] of [['Inter','Inter.ttf',{weight:'100 900'}],['Lucide','Lucide.ttf',{}]]){const f=new FontFace(n,`url(${u})`,o);document.fonts.add(await f.load())}
 for(const [d,q] of Object.entries({newbar:6,new:3,tools:2}))Object.assign(U,await E.views(d,q));
 const c=document.createElement('canvas');c.width=80;c.height=112;const x=c.getContext('2d');x.scale(4,4);x.beginPath();[[1.5,1],[1.5,21],[6.3,16.6],[9.4,24],[13,22.4],[10,15.4],[16.6,15.2]].forEach((p,i)=>i?x.lineTo(...p):x.moveTo(...p));x.closePath();x.fillStyle='#fff';x.strokeStyle='#111';x.lineWidth=1.5;x.lineJoin='round';x.fill();x.stroke();A.cur={bmp:c,w:20,h:28};
}
const INK='#ffffff',TRACK=-.045;
function say(s,t,a,b,o={}){if(plain||t<a||t>=b)return;const d=t-a,k=1-Math.exp(-(o.calm?5:12)*d),size=o.size??230,T=text(s,size*1.2,{weight:o.weight??800,track:o.track??TRACK,color:o.color??INK}),z=mix(o.from??1.12,1,k)*(1+(o.drift??.022)*d)/1.2,w=T.w*z,h=T.h*z,e=o.out?ss(b-.22,b,t):0,x=o.left!=null?o.left-T.pad*z:(o.x??960)-w/2,y=(o.y??540)-h/2-e*size*.25;img(T,{x,y,w,h},{screen:1,a:clamp(d/(o.calm?.35:.07))*(o.a??1)*(1-e),soft:(1-k)*7+e*6})}
function rise(L,t,b,o={}){if(plain||t<L[0][1]||t>b+.3)return;const size=o.size??200,f={weight:800,track:TRACK},q=s=>text(s,size,f).adv,gap=size*.24,all=L.reduce((n,l)=>n+q(l[0]),0)+gap*(L.length-1);let x=o.left??(o.x??960)-all/2;const y0=(o.y??540)-size*.68;
 L.forEach(([s,a,col],i)=>{const T=text(s,size,{...f,color:col??INK}),k=sp(t-a,13,.72),e=clamp((t-b-i*.02)/.26),g=e*e;if(t>a&&e<1){const yy=y0+(1-k)*size*1.15-g*size*1.2;img(T,{x:x-T.pad,y:yy},{screen:1,ang:(1-k)*.10,clip:{x:x-size*.5,y:y0-size*.12,w:T.adv+size,h:size*1.42,r:0},a:clamp((t-a)/.07)})}x+=q(s)+gap})}
const shot=(z,dx,dy,sx,sy)=>{cam.x=dx-(sx-960)/z;cam.y=dy-(sy-540)/z;cam.z=z};
const at=(x,y)=>[(x-cam.x)*cam.z+960,(y-cam.y)*cam.z+540];
const slow=(t,a,z,r=.014)=>z*Math.exp(r*(t-a));   // the camera never stops, and never hurries
const press=t=>{let m=1;for(const c of E.clock.clicks){const d=E.clock.now-c;if(d>-.08&&d<.3)m=Math.min(m,d<0?mix(1,.8,(d+.08)/.08):mix(.8,1,sp(d,26,.5)))}return m};
function cursor(x,y,a,t,s=2.3){if(a<=0)return;const k=s*press(t);img(A.cur,{x,y,w:20*k,h:28*k},{a,screen:1})}
function burst(x,y,d,col=[1,1,1],s=1){if(d<=0||d>.6)return;const k=1-Math.pow(1-d/.6,3),r=(10+74*k)*s;rect({x:x-r,y:y-r,w:2*r,h:2*r,r},{screen:1,line:7*(1-k)*s+.5,col:[...col,1],a:(1-k)*.95});for(let i=0;i<8;i++){const g=i*Math.PI/4+.4,q=(34+66*k)*s,l=20*(1-k)*s+1;rect({x:x+Math.cos(g)*q-l/2,y:y+Math.sin(g)*q-2.5*s,w:l,h:5*s,r:3},{screen:1,ang:g,col:[...col,1],a:1-k})}}
const back=(t,p,o)=>E.mesh([p],t*1.5+3,o);
const flood=(t,list,x,y,o={})=>{let i=0;while(i<list.length-1&&t>=list[i+1][1])i++;const from=Math.max(0,i-2),L=list.slice(from,i+1);E.mesh(L.map(l=>l[0]),t*1.5+3,{...o,rings:L.slice(1).map(l=>{const u=t-l[1];return{x,y,r:(o.v??2.9)*Math.pow(u,.72),s:clamp(1-u*1.5)}})})};
const v=n=>U[n];
const TILES=[[.36,.82,1],[.70,.92,1],[.20,.60,1],[.45,.76,1]];
function logo(t,a,cx,cy,q){for(let i=0;i<4;i++){const k=sp(t-a-i*.07,10,.62),l=clamp((t-a-i*.07)/.12);if(l<=0)continue;const dx=i%2?1:-1,dy=i>1?1:-1,X=cx+dx*(q/2+q*.09)+dx*(1-k)*520,Yy=cy+dy*(q/2+q*.09)+dy*(1-k)*300,z=q*mix(.5,1,k),c=TILES[i],b={x:X-z/2,y:Yy-z/2,w:z,h:z,r:z*.29};rect({x:b.x,y:b.y+z*.12,w:z,h:z,r:b.r},{screen:1,ang:(1-k)*dx*1.6,col:[0,0,0,.18],a:l});rect(b,{screen:1,ang:(1-k)*dx*1.6,col:[...c,1],col2:[c[0]*.55,c[1]*.72,1,1],a:l});rect(b,{screen:1,ang:(1-k)*dx*1.6,line:z*.022,col:[1,1,1,.8],col2:[1,1,1,.12],a:l})}}
// A panel of MyShell on its glass; o.casc lets the lines come one after the other.
function panel(o,x,y,z,t,p={}){const b={x,y,w:o.w*z,h:o.h*z,r:o.r*z};glass(b,{tint:.60,blur:.85,lens:30,edge:26,shadow:.6,...p,r:b.r});paint(o,b,z,p);return b}
const paint=(o,b,z,p={})=>img(o,{x:b.x,y:b.y,w:o.w*z,h:o.h*z},{a:p.a??1,clip:b,...(p.casc!=null?{casc:p.casc,row:[0,1,46/o.h]}:{})});
// A part of a picture, measured in the picture's own units, laid somewhere else in it
const part=(o,b,z,s,d=s,a=1)=>img(o,{x:b.x+d[0]*z,y:b.y+d[1]*z,w:d[2]*z,h:d[3]*z},{a,src:[s[0]/o.w,s[1]/o.h,s[2]/o.w,s[3]/o.h]});
const row=(b,z,x,y,w,h,a,c=[1,1,1,.15])=>rect({x:b.x+x*z,y:b.y+y*z,w:w*z,h:h*z,r:10*z},{col:c,a});
const lines=(t,a,b,L,o)=>L.forEach(([s,q,c],i)=>rise([[s,a+(q??i*.1),c]],t,b,{left:92,...o,y:o.y+i*o.size*1.02}));
const WARM=['#ffd86b','#ff8a5a','#ff6fb0'],COOL=['#8fe9ff','#7fb2ff','#d3a4ff'];
// ---------- 0  Apps share one place
const S=k=>U['bar/apps'].sprites.find(s=>s.key.startsWith(k)),APPS=['start:','Microsoft.Windows.Explorer','Microsoft.WindowsNotepad','Microsoft.WindowsCalculator','Microsoft.Paint','Microsoft.WindowsTerminal','MSEdge','Notes','windows.immersive'];
const MINI=[[4,4],[14,4],[4,14],[14,14]],MS=8.4/26,IN={2:1,3:1,4:1.5,5:1.75};
function groups(t){const open=sp(t-2.5,7,1),z=mix(slow(t,0,4.25,.016),2.95,open);
 shot(z,960,1049,960,mix(690,936,open));flood(t,[['candy',-9],['ocean',1],['grape',2.5]],t<2?870:930,t<2?690:900,{dim:.92});E.snap();
 const gone=i=>i>5||i<3?0:sp(t-IN[i],15,.72),w=388-42*(gone(3)+gone(4)+gone(5)),X=960-w/2,Y=1029,xs=i=>{let n=42*i+13;for(let j=3;j<i;j++)n-=42*gone(j);return X+n+(i==0?0:0)},c={x:X,y:Y,w,h:40,r:20};
 glass(c,{r:20,lens:12,edge:13,tint:.44,blur:.6,shadow:.4});
 const gx=xs(2),gy=Y+6,on=ss(.78,.92,t)*(1-ss(1.0,1.2,t)),tile=sp(t-1,14,.6),real=ss(2.12,2.3,t),pop=1+.13*Math.sin(Math.PI*clamp((t-1)/.3))+.07*Math.sin(Math.PI*clamp((t-1.62)/.2))+.07*Math.sin(Math.PI*clamp((t-1.87)/.2))-.12*Math.sin(Math.PI*clamp((t-2.45)/.18));
 if(on>0)rect({x:gx-4,y:gy-3.5,w:34,h:33,r:9},{col:[.30,.76,1,.55],a:on});
 if(tile>0&&real<1){const q=26*Math.min(1.1,tile)*pop;rect({x:gx+13-q/2,y:gy+13-q/2,w:q,h:q,r:7},{col:[1,1,1,.20],a:1-real})}
 const p=ss(.52,.95,t),drag=[mix(xs(3),gx+7,p),gy-4*Math.sin(Math.PI*p)-2*ss(.5,.6,t)];
 for(const i of [0,1,2,4,5,6,7,8,3]){const s=S(APPS[i]);if(!s)continue;let x=xs(i),y=gy+(i==0?1:0),q=26,a=1;if(i>=2&&i<=5){const k=t<IN[i]?0:sp(t-IN[i],15,.74),m=MINI[i-2];let fx=i==3?drag[0]:X+42*i+13-(i==4?42*gone(3):i==5?42*(gone(3)+gone(4)):0),fy=i==3?drag[1]:gy;x=mix(fx,gx+m[0],k);y=mix(fy,gy+m[1],k)-(i>3?26*Math.sin(Math.PI*clamp(k)):0);q=mix(i==3?26*(1+.12*ss(.5,.62,t)):26,26*MS,k);a=1-real}
  img(s,{x,y,w:q,h:q},{a})}
 // The marks under the icons and the number of messages
 for(const [k,i] of [['dot:Microsoft.Windows.E',1],['dot:Microsoft.WindowsCalc',3],['dot:Microsoft.WindowsTerm',5],['dot:Notes',7]]){const s=S(k);if(s)img(s,{x:xs(i)+s.at[0]-(42*i+13),y:Y+s.at[1]},{a:i==3?1-ss(.45,.6,t):i==5?1-ss(1.6,1.75,t):1})}
 const g=n=>U['group-bar/apps'].sprites.find(s=>s.key==n),G=g('group:1'),D=g('dot:group:1');if(real>0){const q=26*pop;img(G,{x:gx+13-q/2,y:gy+13-q/2,w:q,h:q},{a:real})}img(D,{x:gx+5,y:Y+34},{a:ss(1.1,1.3,t)});
 for(const [k,i] of [['count:Microsoft.WindowsNotepad',2],['count:MSEdge',6]]){const s=S(k);img(s,{x:xs(i)-7,y:Y+1})}
 // Click: what is in it
 if(t>2.5){E.snap();const k=sp(t-2.52,16,.72),o=U.group,n=U['group-named'],s=mix(.35,1,k),b={x:gx+13-180*s,y:Y-12-150*s,w:360*s,h:150*s,r:24};glass(b,{a:clamp((t-2.52)/.1),tint:.55,blur:.8,lens:24,edge:20,shadow:.55});const ty=TM.type.name.t.filter(q=>t>=q).length,al=clamp((t-2.58)/.15);
  if(!ty)img(o,{x:b.x,y:b.y,w:b.w,h:b.h},{a:al,clip:b});else{const e=[24,38,47,52.5,64][ty];part(n,b,1,[0,50,360,100]);part(n,b,1,[0,0,24,50]);part(n,b,1,[200,0,160,50]);part(n,b,1,[196,0,3,50],[e,0,200-e,50]);part(n,b,1,[24,0,e-24,50]);if(t%.5<.32)rect({x:b.x+e+1,y:b.y+20,w:1.2,h:18,r:.6},{col:[.3,.76,1,1]})}}
 E.tilt();say('App groups.',t,-.4,2.42,{size:250,y:270,drift:.012,from:1.03,out:1});rise([['One',2.72],['place.',2.84,WARM]],t,3.86,{size:220,y:205});
 const cx=t<.5?xs(3)+13:t<1.02?drag[0]+13:gx+13,mv=sp(t-1.08,6,1)*(1-sp(t-1.95,7,1)),q=at(cx+mv*70,gy+17-(t>.5&&t<1?4*Math.sin(Math.PI*p):0)+mv*46),far=1-sp(t+.25,7,1),aw=sp(t-3.4,5,1);cursor(q[0]+far*420+aw*330,q[1]+far*300+aw*60,1,t,3.3);burst(q[0],q[1],t-1.0,[.6,.9,1],2.2);burst(q[0],q[1],t-2.5,[1,1,1],1.7)}
// ---------- 4  Every menu
function icons(t){flood(t,[['sunset',-9],['grape',4],['berry',4.5]],420,700,{dim:.86});const z=2.3*slow(t,4,1,.012),x=120,y=705-563*z;E.turn(mix(.13,-.02,sp(t-3.95,5,1)),0);E.snap();const o=U['tray-quick'],b=panel(o,x,y,z,t,{}),ix=b.x+126*z,iy=705;row(b,z,107,544,38,38,ss(4.35,4.45,t));
 const m=U['menu-tray'],mz=2.05,k=sp(t-4.52,16,.66),e=ss(5.82,5.98,t);if(t>4.5){E.snap();const fw=m.w*mz,fh=m.h*mz,s=mix(.3,1,k),c={x:ix+14,y:iy-22-fh*s,w:fw*s,h:fh*s,r:18*mz};glass(c,{a:clamp((t-4.52)/.1)*(1-e),tint:.62,blur:.9,lens:26,edge:22,shadow:.6});const f={...c,w:fw,h:fh};[[4.95,5.2,79],[5.2,5.46,124],[5.5,9,205]].forEach(([a,q,h])=>{if(t>=a&&t<q)row(f,mz,7,h,221,36,1-e,h==205&&t>5.72?[.3,.76,1,.8]:[1,1,1,.17])});img(m,{x:c.x,y:c.y,w:fw,h:fh},{a:1-e,clip:c,casc:(t-4.52)*1.8,row:[0,1,46/m.h]})}
 E.tilt();lines(t,4,5.8,[['Right-click,',0],['restyled.',.5,WARM]],{left:1056,size:150,y:470});
 const X=track([[0,1000],[3.9,ix+2,6,1],[4.66,ix+170,13,1]])(t),Yc=track([[0,1000],[3.9,iy+4,6,1],[4.66,iy-22-(293-90)*mz,14,1],[5.12,iy-22-(293-136)*mz,20,1],[5.36,iy-22-(293-217)*mz,24,1]])(t);cursor(X,Yc,1,t,2.8);burst(X,Yc,t-4.5,[1,1,1],1.4);burst(X,Yc,t-5.75,[.62,.88,1],1.3)}
function wifi(t){flood(t,[['berry',-9],['aurora',6],['sky',7.25]],520,t<7?300:420,{dim:.88});const z=2.42*slow(t,6,1,.012),J=U['wifi-joining'],O=U.wifi,x=100,y=64;E.turn(mix(.13,-.02,sp(t-5.95,5,1)),0);E.snap();const b={x,y,w:384*z,h:440*z,r:28*z},j=t>=7.25;glass(b,{r:b.r,tint:.60,blur:.85,lens:30,edge:26,shadow:.6});
 row(b,z,12,68,360,46,ss(6.3,6.4,t)*(1-ss(6.95,7.05,t)));row(b,z,12,116,360,46,ss(7.08,7.18,t));
 if(j)paint(J,b,z);else{part(O,b,z,[0,0,384,114]);part(J,b,z,[52,117,280,18],[52,126,280,18]);part(J,b,z,[26,126,24,30]);part(J,b,z,[0,164,384,276])}
 const m=U['menu-wifi'],mz=2.3,k=sp(t-6.52,16,.66),e=ss(6.98,7.1,t),mx=x+250*z*1,my=y+96*z;if(t>6.5&&e<1){E.snap();const s=mix(.3,1,k),c={x:mx,y:my,w:m.w*mz*s,h:m.h*mz*s,r:18*mz};glass(c,{a:clamp((t-6.52)/.1)*(1-e),tint:.66,blur:.9,lens:26,edge:22,shadow:.6});row({...c},mz,7,7,190,36,ss(6.72,6.8,t)*(1-e),[1,1,1,.17]);img(m,{x:mx,y:my,w:m.w*mz,h:m.h*mz},{a:1-e,clip:c,casc:(t-6.52)*1.9,row:[0,1,46/m.h]})}
 E.tilt();lines(t,6,6.98,[['Right-click',0],['Wi-Fi.',.25,COOL]],{left:1080,size:150,y:760});rise([['Connecting…',7.25,['#ffffff','#bfe8ff']]],t,7.9,{left:1080,size:134,y:640});
 const X=track([[0,1000],[5.9,mx-4,6,1],[6.62,mx+90,9,1],[7.0,x+190*z,10,1]])(t),Yc=track([[0,900],[5.9,my-4,6,1],[6.62,my+26*mz,9,1],[7.0,y+142*z,10,1]])(t);cursor(X,Yc,1,t,2.8);burst(X,Yc,t-6.5,[1,1,1],1.4);burst(X,Yc,t-7.25,[.62,.88,1],1.5)}
// ---------- 8  The task manager
function tasks(t){const Z=1.33,o=U['tool-tasks-open'],n=U['tool-tasks-numbers'],x=970,y=46,k=sp(t-10.25,6.5,1),fx=x+330*Z,fy=y+243*Z;const z=mix(slow(t,8,1,.012),2.35,k)*(1+.012*Math.max(0,t-10.6));shot(z,mix(960,fx,k),mix(540,fy,k),960,mix(540,470,k));
 flood(t,[['sky',-9],['ocean',8],['grape',9],['lime',11]],t<10.9?1400:fx-35*Z,t<10.9?540:y+218*Z,{dim:.84});const i=sp(t-7.96,6,.8);E.turn(mix(.55,mix(-.10,0,k),i),mix(.12,0,i));E.snap();
 const b={x,y,w:660*Z,h:742*Z,r:28*Z};glass(b,{r:b.r,tint:.60,blur:.85,lens:30,edge:26,shadow:.6});const w=ss(8.98,9.06,t);if(w<1)paint(n,b,Z,{a:1-w,casc:(t-7.96)*1.3});if(w>0)paint(o,b,Z,{a:1,casc:(t-9)*1.4});
 // Efficiency mode: the leaf that the panel shows for another program
 const hv=ss(10.6,10.75,t)-ss(11.5,11.7,t)*0;if(hv>0)rect({x:b.x+354*Z,y:b.y+240*Z,w:152*Z,h:31*Z,r:15.5*Z},{col:t>10.98?[.25,.85,.5,.42]:[1,1,1,.16],a:hv});
 if(t>11){const q=sp(t-11.02,13,.5),s=18*q;const T=text('\ue2de',40,{font:'Lucide',weight:400,track:0,color:'#5fe08a',q:3});img(T,{x:b.x+(290-s/2)*Z,y:b.y+(218-s*.62)*Z,w:s*Z*T.w/T.adv,h:s*Z*T.h/T.adv},{a:clamp((t-11)/.08)})}
 E.tilt();const dk=ss(10.3,10.6,t);if(dk>0){rect({x:0,y:600,w:W,h:200},{screen:1,col:[.01,.03,.08,0],col2:[.01,.03,.08,.96],a:dk});rect({x:0,y:799,w:W,h:282},{screen:1,col:[.01,.03,.08,.96],a:dk})}
 lines(t,8,8.72,[['Task',0],['manager.',.12,COOL]],{size:196,y:440});lines(t,9,10.2,[['Every',0],['process.',.25,WARM]],{size:196,y:440});rise([['Efficiency',10.5],['mode.',10.65,['#b8ffd0','#58e08c']]],t,11.86,{left:92,size:168,y:930});
 const X=track([[0,2100],[8.6,x+300*Z,4,1],[10.3,x+452*Z,6,1]])(t),Yc=track([[0,1000],[8.6,y+420*Z,4,1],[10.3,y+253*Z,6,1]])(t),c=at(X,Yc);cursor(c[0],c[1],ss(8.4,8.6,t),t,mix(2.5,3.3,k));burst(c[0],c[1],t-11,[.6,1,.75],2)}
// ---------- 12  One click
function update(t){const o=U.update,Z=1.86*slow(t,12,1,.012),x=980,y=66;flood(t,[['lime',-9],['candy',12],['sky',13]],x+361*Z,y+461*Z,{dim:.88});const i=sp(t-11.96,6,.8);E.turn(mix(.45,-.07,i),mix(.1,0,i));E.snap();const pr=-.03*Math.sin(Math.PI*clamp((t-12.95)/.2)),z=Z*(1+pr),b=panel(o,x-440*Z*pr/2,y-498*Z*pr/2,z,t,{casc:(t-11.96)*1.4});const h=ss(12.7,12.85,t);if(h>0)rect({x:b.x+305*z,y:b.y+442*z,w:113*z,h:38*z,r:12*z},{col:[1,1,1,t>13?.45:.22],a:h});
 E.tilt();lines(t,12,12.7,[['One',0],['click.',.25,WARM]],{size:236,y:430});lines(t,13,13.9,[['Up to',0],['date.',.12,COOL]],{size:236,y:430});
 const X=track([[0,1500],[12.1,x+372*Z,6,1]])(t),Yc=track([[0,1200],[12.1,y+466*Z,6,1]])(t);cursor(X,Yc,1,t,3);burst(X,Yc,t-13,[1,1,1],2.6)}
// ---------- 14  The name, and thanks
function end_(t){flood(t,[['sky',-9],['grape',14],['night',14.25]],960,300,{dim:mix(.95,1.25,ss(14.2,15,t)),v:3});logo(t,14,960,185,92);E.title('MyShell',960,268,220,t,14.3,1e9,{center:1});rise([['0.8.4',15,WARM],['is',15.1],['here.',15.16]],t,99,{size:84,y:628});rise([['Free.',16],['Open',16.25],['source.',16.3],['For',16.5],['Windows',16.55],['11.',16.6]],t,99,{size:52,y:726});
 const a=ss(17,17.4,t),w=1010,b={x:960-w/2,y:800+(1-sp(t-17,9,.8))*40,w,h:100,r:50};E.snap();glass(b,{a,tint:.30,blur:.6,lens:22,edge:26,rim:1,glow:1.4});const T=text('Built on Smooth',36,{weight:750,track:-.02}),S=text('by fursonek and contributors. Thank you.',30,{weight:500,track:-.01,color:'#ffffffe0'}),x=960-(T.adv+18+S.adv)/2;img(T,{x:x-T.pad,y:b.y+50-T.h/2},{a});img(S,{x:x+T.adv+18-S.pad,y:b.y+51-S.h/2},{a});
 say('cssurajhegde13-stack.github.io/myshell',t,17.5,99,{size:38,y:957,weight:650,track:-.01,color:['#9be3ff','#ffb3dc'],calm:1,from:1,drift:0});say('An early version. The panels are real, with made-up data. The scenes are staged.',t,17.75,99,{size:22,y:1028,weight:500,track:0,color:'#ffffffa8',calm:1,from:1,drift:0})}
export {groups,icons,wifi,tasks,update,S,APPS,panel,lines,logo};
