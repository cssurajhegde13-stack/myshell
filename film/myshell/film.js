// The film: one feature after the other, 120 beats a minute. scenes.json says which scene is seen when; shell.js and news.js hold them.
import * as E from './engine.js';
import * as O from './shell.js';
import * as C from './news.js';
const {W,H,mix,clamp,ss,sp,glass,img,rect,text}=E,{shot,at,slow,say,rise,cursor,burst,flood,WARM,COOL}=O;
export const SPEED=1;const Y=1049,B=1072;let SC,T;
export async function ready(){[SC,T]=await Promise.all(['scenes.json','times.json'].map(async f=>(await fetch(f)).json()));await O.ready();await C.ready();E.clock.clicks=[...T.click,...T.right]}
const RAIN=['#ffd45e','#ff7a5c','#ff5fa8','#b39bff'];
// ---------- 0  How it was
function before(t){shot(slow(t,0,4.25,.016),960,Y,960,690);flood(t,[['grey',-9]],960,540,{dim:.80});
 rect({x:400,y:1022,w:1120,h:54,r:0},{col:[.115,.12,.135,1]});rect({x:400,y:1022,w:1120,h:.5,r:0},{col:[1,1,1,.16]});
 C.APPS.forEach((k,i)=>{const s=C.S(k);if(s)img(s,{x:766+13+42*i,y:Y-14+(i?0:1),w:26,h:26},{mul:[.72,.73,.76]})});
 say('Make Windows',t,-.4,9,{size:250,y:270,drift:.012,from:1.03,color:'#e9ebf0'});const k=sp(t-.35,3.4,1),q=at(960+9,Y+6);cursor(mix(1560,q[0],k),mix(1010,q[1],k),1,t,3.3)}
// ---------- 2  And how it is
// So far back that both ends of the bar are seen, which has its middle a little left of the pill's.
const whole=t=>1.025*(1+.006*(t-2)),MID=953;
function alive(t){const k=sp(t-2,6.4,1);shot(mix(4.25,whole(t),k),mix(960,MID,k),mix(Y,1080,k),960,mix(690,1066,k));flood(t,[['grey',-9],['candy',2],['sunset',2.22],['sky',2.5]],960,mix(690,1030,k),{dim:.95,v:3.1});O.bar(t+2.42,0,1,1);
 rise([['feel',2.02],['alive.',2.2,RAIN]],t,3.86,{size:330,y:470});burst(969+4,714+4,t-2,[1,1,1],2.2)}
function name(t){shot(whole(t),MID,1080,960,1066);flood(t,[['sky',-9],['grape',4]],960,400,{dim:.95,v:3});O.bar(t+2.42,0,1,1);C.logo(t,3.98,960,262,112);E.title('MyShell',960,400,300,t,4.2,1e9,{center:1})}
// ---------- 22  A question, and the answer in its place
const number=(s,t,a,size,y=205)=>{if(O.plain)return;E.counter(s,960,y-size*.68,size,t+.06,a,1e9,{font:{weight:800,track:-.05,color:RAIN},w:16,step:.022});const d=t-a;for(let i=0;i<3;i++){const r=1300*Math.pow(clamp((d-i*.07)/.8),.7);if(d>0)rect({x:960-r,y:y-r,w:2*r,h:2*r,r},{screen:1,line:22*(1-clamp(d/.8))+1,col:[1,1,1,.30],a:1-clamp(d/.75)})}};
function search0(t){O.ask_(t,0);rise([['Ask',36],['it',36.08],['anything.',36.16,WARM]],t,37.08,{size:220,y:205});number('432',t,37.4,330)}
function search1(t){O.ask_(t,2);rise([['Really',40.2],['anything.',40.32,COOL]],t,41.12,{size:220,y:205});number('330 metres',t,41.45,215,150)}
// ---------- 63  The name, and thanks
function end(t){flood(t,[['sky',-9],['grape',63],['night',63.25]],960,300,{dim:mix(.95,1.25,ss(63.2,64,t)),v:3});C.logo(t,63,960,190,96);E.title('MyShell',960,280,230,t,63.3,1e9,{center:1});rise([['Free.',64],['Open',64.5],['source.',64.58,RAIN]],t,99,{size:92,y:650});rise([['For',65],['Windows',65.06],['11.',65.12]],t,99,{size:52,y:744});
 const a=ss(66,66.4,t),w=1010,b={x:960-w/2,y:808+(1-sp(t-66,9,.8))*40,w,h:100,r:50};E.snap();glass(b,{a,tint:.30,blur:.6,lens:22,edge:26,rim:1,glow:1.4});const Q=text('Built on Smooth',36,{weight:750,track:-.02}),S=text('by fursonek and contributors. Thank you.',30,{weight:500,track:-.01,color:'#ffffffe0'}),x=960-(Q.adv+18+S.adv)/2;img(Q,{x:x-Q.pad,y:b.y+50-Q.h/2},{a});img(S,{x:x+Q.adv+18-S.pad,y:b.y+51-S.h/2},{a});
 say('cssurajhegde13-stack.github.io/myshell',t,66.75,99,{size:38,y:962,weight:650,track:-.01,color:['#9be3ff','#ffb3dc'],calm:1,from:1,drift:0});say('An early version. The panels are real, with made-up data. The scenes are staged.',t,67.1,99,{size:22,y:1032,weight:500,track:0,color:'#ffffffa8',calm:1,from:1,drift:0})}
const F={before,alive,name,search0,search1,end,walk:O.walk,states:O.states,home:O.home,tools:O.tools,reply:O.reply,player:O.player,lens:O.lens,folder:O.folder,deck:O.deck,bento:O.bento,groups:C.groups,icons:C.icons,wifi:C.wifi,tasks:C.tasks,update:C.update};
function scene(t){E.clock.now=t;E.begin(Math.round(t*60));let i=SC.length-1;while(t<SC[i][0]-1e-6)i--;const [a,n,l,v]=SC[i];F[n](l+(t-a)*v);E.tilt()}
export function draw(t,open=.0095){
 const L=E.log,go=(u,first)=>{L.list=[];scene(u);E.look(first);return L.list};let n=1;const a=go(t,1),b=go(t+open);let far=0;if(a.length!=b.length)far=40;else for(let i=0;i<a.length;i++){const d=Math.abs(a[i]-b[i]);if(d>far&&d<900)far=d}n=clamp(Math.ceil(far/1.15)+1,2,30);for(let i=1;i<n-1;i++)go(t+open*i/(n-1));
 E.end(t>99?1:1-ss(69.5,70.4,t),[0,0,99,0],.28);return n}
