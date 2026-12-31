import {WALL,PAL,MESH} from './wall.js';
export const W=1920,H=1080;
export const clock={now:0,clicks:[]};
export const clamp=(x,a=0,b=1)=>Math.min(b,Math.max(a,x)), mix=(a,b,t)=>a+(b-a)*t, ss=(a,b,x)=>{x=clamp((x-a)/(b-a));return x*x*(3-2*x)};
// The springs of the program: how far something has come after t seconds.
export function sp(t,w=18,z=.8){if(t<=0)return 0;if(z>=1)return 1-Math.exp(-w*t)*(1+w*t);const d=w*Math.sqrt(1-z*z);return 1-Math.exp(-z*w*t)*(Math.cos(d*t)+z*w/d*Math.sin(d*t))}
// A value that is sent somewhere else at certain times; springs add up, so nothing ever jumps.
export const track=(k,w=18,z=.8)=>t=>{let v=k[0][1];for(let i=1;i<k.length;i++)if(t>k[i][0])v+=(k[i][1]-k[i-1][1])*sp(t-k[i][0],k[i][2]??w,k[i][3]??z);return v};
export const canvas=document.createElement('canvas');
export let K=1;
let g,progs={},fb={},now=0,frame=0;
export const cam={x:960,y:540,z:1}; let hom=[1,0,0,0,1,0,0,0,1];
// Seen a little from the side: turned about the upright and the level axis.
export const turn=(y,x=0)=>{hom=[Math.cos(y),0,0,0,Math.cos(x),0,Math.sin(y)/1700,Math.sin(x)/1700,1]};
export const tilt=m=>{hom=m||[1,0,0,0,1,0,0,0,1]};
const VS=`#version 300 es
uniform vec4 box;uniform vec3 cam;uniform float pad,ang;uniform mat3 hom;out vec2 p,uv;
void main(){vec2 c=vec2(gl_VertexID&1,gl_VertexID>>1);vec2 h=box.zw*.5+pad;p=(c*2.-1.)*h;uv=p/box.zw+.5;float s=sin(ang),k=cos(ang);vec2 r=vec2(k*p.x-s*p.y,s*p.x+k*p.y);
vec2 q=(box.xy+box.zw*.5+r-cam.xy)*cam.z;vec3 o=hom*vec3(q,1.);gl_Position=vec4(o.x/960.,-o.y/540.,0.,o.z);}`;
const HD=`#version 300 es
precision highp float;out vec4 o;in vec2 p,uv;
float sd(vec2 p,vec2 b,float r){r=min(r,min(b.x,b.y));vec2 q=abs(p)-b+r;return length(max(q,0.))+min(max(q.x,q.y),0.)-r;}
float h1(vec2 p){return fract(sin(dot(p,vec2(12.9898,78.233)))*43758.5453);}
`;
const FS={
wall:`uniform float K,dim,zz;uniform vec2 pan;uniform vec4 side,ring;uniform vec3 palA[6],palB[6];${WALL.replace('uniform vec3 pal[6];','vec3 pal[6];')}
void main(){vec2 u=gl_FragCoord.xy/(1080.*K);u.y=1.-u.y;vec2 s=(u-vec2(.8889,.5));vec2 q=s/zz+vec2(.8889,.5)+pan;vec2 R=u-ring.xy;float D=length(R)+1e-4,e=exp(-pow((D-ring.z)/.13,2.))*ring.w;q-=R/D*e*.13;float k=smoothstep(ring.z+.07,ring.z-.07,D);for(int i=0;i<6;i++)pal[i]=mix(palA[i],palB[i],k);vec3 c=wall(q);c+=pal[4]*e*.38;
 c*=mix(1.,dim,1.);c*=mix(1.,side.z,smoothstep(side.y,side.x,u.x*1080.));o=vec4(c,1);}`,
mesh:`uniform float K,dim,zz,t,cnt;uniform vec2 pan;uniform vec4 side;uniform vec3 P[24];uniform vec4 R[3];
vec3 mesh(vec2 p,int k){float s=t+float(k)*7.;vec2 q=p;q+=.17*vec2(sin(p.y*2.3+s*.31),cos(p.x*1.9-s*.27));q+=.07*vec2(sin(q.y*5.1-s*.40),cos(q.x*4.3+s*.36));vec3 c=vec3(0);float w=0.;
 for(int i=0;i<5;i++){float f=float(i);vec2 m=vec2(.889+.84*cos(s*(.10+.03*f)+f*1.257+1.),.5+.54*sin(s*(.12+.025*f)+f*2.5));float e=exp(-dot(q-m,q-m)*5.2)+.0015;vec3 h=P[k*6+i];c+=e*h*h;w+=e;}c/=w;
 c*=1.+.15*sin(q.x*3.1+q.y*5.3+s*.35);vec3 h=P[k*6+5];c=mix(c,h*h,.42*smoothstep(.1,1.15,q.y));return sqrt(max(c,0.));}
void main(){vec2 u=gl_FragCoord.xy/(1080.*K);u.y=1.-u.y;vec2 q=(u-vec2(.8889,.5))/zz+vec2(.8889,.5)+pan;vec3 glow=vec3(0);vec2 off=vec2(0);
 for(int i=0;i<3;i++){if(float(i)+1.>=cnt)break;vec2 r=u-R[i].xy;float D=length(r)+1e-4,e=exp(-pow((D-R[i].z)/.09,2.))*R[i].w;off+=r/D*e*.15;glow+=P[(i+1)*6]*e*.42;}q-=off;vec3 c=mesh(q,0);
 for(int i=0;i<3;i++){if(float(i)+1.>=cnt)break;float D=length(u-R[i].xy),k=smoothstep(R[i].z+.03,R[i].z-.03,D);if(k>0.)c=mix(c,mesh(q,i+1),k);}
 c+=glow;c*=dim;c*=mix(1.,side.z,smoothstep(side.y,side.x,u.x*1080.));o=vec4(c,1);}`,
copy:`uniform sampler2D a;void main(){o=texture(a,uv);}`,
blur:`uniform sampler2D a;uniform vec2 d;void main(){vec2 u=gl_FragCoord.xy/vec2(textureSize(a,0));vec4 c=vec4(0);float w=0.;for(int i=-12;i<=12;i++){float k=exp(-float(i*i)/50.);c+=k*textureLod(a,u+d*float(i),0.);w+=k;}o=c/w;}`,
glass:`uniform sampler2D C,B1,B2;uniform vec4 box;uniform vec3 cam;uniform float K,r,a,tint,blur,lens,edge,rim,sat,shadow,glow;uniform vec3 tc;uniform float cnt,goo;uniform vec4 bs[16],rs[16];
float SD(vec2 p,vec2 b,float r){if(cnt<.5)return sd(p,b,r);float d=1e5;for(int i=0;i<16;i++){if(float(i)>=cnt)break;float e=sd(p-bs[i].xy,bs[i].zw,rs[i].x);float h=max(goo-abs(d-e),0.)/goo;d=min(d,e)-h*h*goo*.25;}return d;}
void main(){vec2 b=box.zw*.5;float d=SD(p,b,r),px=length(vec2(dFdx(d),dFdy(d)));vec2 e=vec2(.5,0.);
 vec2 n=normalize(vec2(SD(p+e.xy,b,r)-SD(p-e.xy,b,r),SD(p+e.yx,b,r)-SD(p-e.yx,b,r))+1e-6);
 float in_=smoothstep(.75*px,-.75*px,d);
 float sh=shadow*(.55*exp(-max(d,0.)*max(d,0.)/900.)+.30*exp(-max(d,0.)/9.))*smoothstep(-40.,10.,p.y+b.y);
 float t=clamp(1.+d/edge,0.,1.);float bend=1.-sqrt(max(0.,1.-t*t));vec2 R=vec2(1920.,1080.)*K;vec2 u=gl_FragCoord.xy/R;
 vec2 off=vec2(-n.x,n.y)*bend*lens*cam.z*K/R; vec2 f0=cnt<.5?p/max(b.x,b.y):(p-bs[0].xy)/max(bs[0].z,bs[0].w);f0/=max(1.,length(f0));off+=vec2(-f0.x,f0.y)*lens*.10*cam.z*K/R;
 vec3 s=vec3(texture(C,u+off*1.05).r,texture(C,u+off).g,texture(C,u+off*.95).b);
 vec3 m1=texture(B1,u+off).rgb,m2=texture(B2,u+off).rgb;vec3 m=blur<.5?mix(s,m1,blur*2.):mix(m1,m2,blur*2.-1.);
 float l=dot(m,vec3(.2126,.7152,.0722));m=mix(vec3(l),m,sat);m=mix(m,tc,tint);
 m+=glow*t*t*t*.16*(1.-tint*.5);float L=dot(n,normalize(vec2(-.55,-.83)));float hl=.16+.84*pow(abs(L),2.5)*(L>0.?1.:.65);
 float line=exp(-pow((d+.9*px)/(1.05*px),2.))+.35*exp(-pow((d+2.5*px)/(2.2*px),2.));m+=rim*hl*line*.75;
 float al=in_*a;o=vec4(m*al,al)+vec4(0,0,0,sh*(1.-in_)*a);}`,
img:`uniform sampler2D t;uniform float casc;uniform vec3 row;uniform vec4 box,clip;uniform vec2 cp;uniform float cr,a,soft,wipe,wsoft,low,K,back;uniform vec3 mul;uniform vec4 src;
void main(){vec2 q=src.xy+uv*src.zw;float ck=1.;if(casc>=0.){ck=clamp((casc-(row.x+uv.y*row.y)*.26)/.42,0.,1.);ck=1.-pow(1.-ck,3.);q.y-=(1.-ck)*row.z;}if(q.x<0.||q.y<0.||q.x>1.||q.y>1.){o=vec4(0);return;}vec4 c;float L=textureQueryLodX();if(soft>0.){vec2 ts=vec2(textureSize(t,0));vec2 d=soft/ts;c=vec4(0);float w=0.;for(int i=-3;i<=3;i++)for(int j=-3;j<=3;j++){float k=exp(-float(i*i+j*j)/5.);c+=k*textureLod(t,q+vec2(i,j)*d,max(0.,log2(soft)+.5));w+=k;}c/=w;}else c=texture(t,q);
 c.rgb*=mul;float al=a*ck;if(wipe>=0.)al*=mix(1.,low,smoothstep(-wsoft,wsoft,uv.x*box.z-wipe));
 vec2 g=p-cp;float d=sd(g,clip.zw*.5,cr),px=length(vec2(dFdx(g.x),dFdy(g.y)))*.7;if(clip.z>0.)al*=smoothstep(px,-px,d);o=c*al;}`.replace('float L=textureQueryLodX();',''),
rect:`uniform vec4 box;uniform vec4 col,col2;uniform float r,line;void main(){float d=sd(p,box.zw*.5,r),px=fwidth(d);float al=smoothstep(.7*px,-.7*px,d);if(line>0.)al*=smoothstep(-line-.7*px,-line+.7*px,d);vec4 c=mix(col,col2,uv.y);o=vec4(c.rgb*c.a,c.a)*al;}`,
acc:`uniform sampler2D a;void main(){vec3 c=texelFetch(a,ivec2(gl_FragCoord.xy),0).rgb;o=vec4(c*c,1.);}`,
post:`uniform sampler2D a;uniform float K,fade,fr,vig,n;uniform vec4 rip;void main(){vec2 u=gl_FragCoord.xy/(vec2(1920.,1080.)*K);vec2 q=vec2(u.x*1.7778,1.-u.y)-rip.xy;float D=length(q)+1e-4;float w=exp(-pow((D-rip.z)/.085,2.))*rip.w;vec2 m=vec2(q.x/1.7778,-q.y)/D*w;vec3 c=sqrt(vec3(texture(a,u-m*1.14).r,texture(a,u-m).g,texture(a,u-m*.86).b)/n);vec2 v=u-.5;c*=1.-vig*dot(v,v)*1.1;c*=fade;c+=(h1(gl_FragCoord.xy+fr*7.13)-.5)/170.;o=vec4(c,1);}`};
function prog(k){const P=g.createProgram();for(const [t,s] of [[g.VERTEX_SHADER,VS],[g.FRAGMENT_SHADER,HD+FS[k]]]){const o=g.createShader(t);g.shaderSource(o,s);g.compileShader(o);if(!g.getShaderParameter(o,g.COMPILE_STATUS))console.error('FAIL '+k+' '+g.getShaderInfoLog(o));g.attachShader(P,o)}g.linkProgram(P);const u={};for(let i=0,n=g.getProgramParameter(P,g.ACTIVE_UNIFORMS);i<n;i++){const a=g.getActiveUniform(P,i);u[a.name.replace('[0]','')]=[g.getUniformLocation(P,a.name),a.type]}progs[k]={P,u}}
function target(w,h,mips){const t=g.createTexture();g.bindTexture(g.TEXTURE_2D,t);const n=mips?Math.floor(Math.log2(Math.max(w,h)))+1:1;g.texStorage2D(g.TEXTURE_2D,n,g.RGBA16F,w,h);par(mips);const f=g.createFramebuffer();g.bindFramebuffer(g.FRAMEBUFFER,f);g.framebufferTexture2D(g.FRAMEBUFFER,g.COLOR_ATTACHMENT0,g.TEXTURE_2D,t,0);return{t,f,w,h}}
const par=m=>{g.texParameteri(g.TEXTURE_2D,g.TEXTURE_MIN_FILTER,m?g.LINEAR_MIPMAP_LINEAR:g.LINEAR);g.texParameteri(g.TEXTURE_2D,g.TEXTURE_MAG_FILTER,g.LINEAR);g.texParameteri(g.TEXTURE_2D,g.TEXTURE_WRAP_S,g.CLAMP_TO_EDGE);g.texParameteri(g.TEXTURE_2D,g.TEXTURE_WRAP_T,g.CLAMP_TO_EDGE)};
export function start(k=1){K=k;canvas.width=W*K;canvas.height=H*K;g=canvas.getContext('webgl2',{alpha:false,antialias:false,preserveDrawingBuffer:true,powerPreference:'high-performance'});g.getExtension('EXT_color_buffer_float');Object.keys(FS).forEach(prog);
 fb.S=target(W*K,H*K);fb.A=target(W*K,H*K);fb.C=target(W*K,H*K,1);for(const n of ['a1','b1'])fb[n]=target(480,270);for(const n of ['a2','b2'])fb[n]=target(240,135);g.enable(g.BLEND);g.blendFunc(g.ONE,g.ONE_MINUS_SRC_ALPHA)}
function use(k,u,tex={}){const {P,u:L}=progs[k];g.useProgram(P);let i=0;for(const n in tex){g.activeTexture(g.TEXTURE0+i);g.bindTexture(g.TEXTURE_2D,tex[n]);L[n]&&g.uniform1i(L[n][0],i);i++}
 for(const n in u){const l=L[n];if(!l)continue;const v=u[n];switch(l[1]){case g.FLOAT:g.uniform1f(l[0],v);break;case g.FLOAT_VEC2:g.uniform2fv(l[0],v);break;case g.FLOAT_VEC3:g.uniform3fv(l[0],v);break;case g.FLOAT_VEC4:g.uniform4fv(l[0],v);break;case g.FLOAT_MAT3:g.uniformMatrix3fv(l[0],true,v)}}g.drawArrays(g.TRIANGLE_STRIP,0,4)}
const FULL={box:[0,0,W,H],cam:[960,540,1],pad:0,ang:0,hom:[1,0,0,0,1,0,0,0,1]};
const to=f=>{g.bindFramebuffer(g.FRAMEBUFFER,f?f.f:null);g.viewport(0,0,f?f.w:W*K,f?f.h:H*K)};
export function begin(fr){frame=fr;to(fb.S);cam.x=960;cam.y=540;cam.z=1;tilt()}
export function wall({a='dusk',b='dusk',ring=[0,0,-1,0],wt=0,dim=1,zoom=1,pan=[0,0],side=[0,1,1,0]}){const A=PAL[a],B=PAL[b];g.disable(g.BLEND);use('wall',{...FULL,K,dim,zz:zoom,pan,side,wt,ring,palA:A,palB:B});g.enable(g.BLEND)}
// Running colours. Up to three rings carry further palettes over the first: {x, y, r, s}.
export function mesh(pals,t,{rings=[],dim=1,zoom=1,pan=[0,0],side=[0,1,1,0]}={}){const P=new Float32Array(72),R=new Float32Array(12);pals.slice(0,4).forEach((p,i)=>P.set(MESH[p],i*18));rings.slice(0,3).forEach((r,i)=>R.set([r.x/1080,r.y/1080,r.r,r.s??0],i*4));g.disable(g.BLEND);use('mesh',{...FULL,K,dim,zz:zoom,pan,side,t,cnt:Math.min(pals.length,4),P,R});g.enable(g.BLEND)}
// Remember what has been drawn: that is what the glass from here on looks at.
export function snap(){g.disable(g.BLEND);g.bindFramebuffer(g.READ_FRAMEBUFFER,fb.S.f);g.bindFramebuffer(g.DRAW_FRAMEBUFFER,fb.C.f);g.blitFramebuffer(0,0,W*K,H*K,0,0,W*K,H*K,g.COLOR_BUFFER_BIT,g.NEAREST);g.bindTexture(g.TEXTURE_2D,fb.C.t);g.generateMipmap(g.TEXTURE_2D);
 const down=(s,f)=>{to(f);use('copy',{...FULL},{a:s.t})};
 const bl=(a,b,s)=>{to(b);use('blur',{...FULL,d:[s/a.w,0]},{a:a.t});to(a);use('blur',{...FULL,d:[0,s/a.h]},{a:b.t})};
 down(fb.C,fb.a1);bl(fb.a1,fb.b1,.5);down(fb.a1,fb.a2);bl(fb.a2,fb.b2,1.3);to(fb.S);g.enable(g.BLEND)}
const V=s=>s?[960,540,1]:[cam.x,cam.y,cam.z];
export function glass(b,o={}){if((o.a??1)<=.002||b.w<1||b.h<1)return;if(!o.cnt)note(b,b.w,b.h,o.screen);use('glass',{box:[b.x,b.y,b.w,b.h],cam:V(o.screen),pad:46,ang:0,hom,K,r:b.r??20,a:1,tint:.5,tc:[0,0,0],blur:.62,lens:26,edge:20,rim:.75,sat:1.25,shadow:.42,glow:1,cnt:0,goo:1,...o},{C:fb.C.t,B1:fb.a1.t,B2:fb.a2.t})}
export function drops(list,goo,o={}){list=list.filter(b=>b.w>1&&b.h>1).slice(0,16);if(!list.length)return;const x0=Math.min(...list.map(b=>b.x))-goo,y0=Math.min(...list.map(b=>b.y))-goo,x1=Math.max(...list.map(b=>b.x+b.w))+goo,y1=Math.max(...list.map(b=>b.y+b.h))+goo,cx=(x0+x1)/2,cy=(y0+y1)/2;list.forEach(b=>note(b,b.w,b.h,o.screen));const A=new Float32Array(64),R=new Float32Array(64);list.forEach((b,i)=>{A.set([b.x+b.w/2-cx,b.y+b.h/2-cy,b.w/2,b.h/2],i*4);R[i*4]=b.r??Math.min(b.w,b.h)/2});glass({x:x0,y:y0,w:x1-x0,h:y1-y0},{...o,cnt:list.length,goo:Math.max(goo,.01),bs:A,rs:R})}
export function rect(b,o={}){if((o.a??1)<=.002)return;if((o.a??1)>.04)note(b,b.w,b.h,o.screen);const c=o.col??[1,1,1,1],d=o.col2??c,a=o.a??1;use('rect',{box:[b.x,b.y,b.w,b.h],cam:V(o.screen),pad:1,ang:o.ang??0,hom,r:b.r??0,line:o.line??0,col:[c[0],c[1],c[2],(c[3]??1)*a],col2:[d[0],d[1],d[2],(d[3]??1)*a]})}
// t: {bmp,tex,w,h}
const live=new Set();
function tex(t){if(!t.tex){t.tex=g.createTexture();g.bindTexture(g.TEXTURE_2D,t.tex);g.pixelStorei(g.UNPACK_PREMULTIPLY_ALPHA_WEBGL,!(t.bmp instanceof ImageBitmap));const w=t.bmp.width,h=t.bmp.height;g.texStorage2D(g.TEXTURE_2D,Math.floor(Math.log2(Math.max(w,h)))+1,g.RGBA8,w,h);g.texSubImage2D(g.TEXTURE_2D,0,0,0,g.RGBA,g.UNSIGNED_BYTE,t.bmp);g.generateMipmap(g.TEXTURE_2D);par(1);live.add(t)}t.used=frame;return t.tex}
export function tidy(){for(const t of live)if(Math.abs(frame-t.used)>90){g.deleteTexture(t.tex);t.tex=null;live.delete(t)}}
export function img(t,b,o={}){if(!t||(o.a??1)<=.002)return;const w=b.w??t.w,h=b.h??t.h,c=o.clip;if((o.a??1)>.04){note(b,w,h,o.screen);if(o.casc>=0&&o.casc<.7&&o.row)for(let i=0;i<5;i++){const k=clamp((o.casc-(o.row[0]+i/4*o.row[1])*.26)/.42),m=(1-(1-Math.pow(1-k,3)))*o.row[2]*h*V(o.screen)[2];log.list.push(m,m,m,m)}}use('img',{box:[b.x,b.y,w,h],cam:V(o.screen),pad:0,ang:o.ang??0,hom,K,a:o.a??1,soft:o.soft>.15?o.soft:0,wipe:o.wipe??-1,wsoft:o.wsoft??10,casc:o.casc??-1,row:o.row??[0,1,0],low:o.low??.3,mul:o.mul??[1,1,1],src:o.src??[0,0,1,1],clip:c?[0,0,c.w,c.h]:[0,0,0,0],cr:c?.r??0,cp:c?[c.x+c.w/2-b.x-w/2,c.y+c.h/2-b.y-h/2]:[0,0]},{t:tex(t)})}
// One look through the open shutter is added to the others; `end` shows them all as one picture.
let looks=0;
export function look(first){to(fb.A);if(first){g.clearColor(0,0,0,0);g.clear(g.COLOR_BUFFER_BIT);looks=0}g.blendFunc(g.ONE,g.ONE);use('acc',FULL,{a:fb.S.t});g.blendFunc(g.ONE,g.ONE_MINUS_SRC_ALPHA);looks++}
export function end(fade=1,rip=[0,0,-1,0],vig=.55){to(null);g.disable(g.BLEND);use('post',{...FULL,K,fade,fr:frame%61,vig,rip,n:looks},{a:fb.A.t});g.enable(g.BLEND);tidy()}
// Where everything is drawn, to know how far it moves while the shutter is open.
export const log={list:[]};
const note=(b,w,h,s)=>{const c=V(s);log.list.push((b.x-c[0])*c[2],(b.y-c[1])*c[2],(b.x+w-c[0])*c[2],(b.y+h-c[1])*c[2])};
// Words
const words={},mc=document.createElement('canvas').getContext('2d');
export function text(s,size=64,o={}){const k=s+size+JSON.stringify(o);if(words[k])return words[k];const {weight=700,color='#fff',track=-.025,q=1.5,font='Inter'}=o,f=`${weight} ${size*q}px ${font}`,c=document.createElement('canvas'),x=c.getContext('2d');mc.font=f;mc.letterSpacing=track*size*q+'px';const w=mc.measureText(s).width,p=size*.12;c.width=Math.ceil(w+2*p*q);c.height=Math.ceil(size*1.36*q);x.font=f;x.letterSpacing=track*size*q+'px';if(Array.isArray(color)){const l=x.createLinearGradient(0,0,c.width,c.height*.3);color.forEach((v,i)=>l.addColorStop(i/(color.length-1),v));x.fillStyle=l}else x.fillStyle=color;x.textBaseline='alphabetic';x.fillText(s,p*q,size*1.02*q);return words[k]={bmp:c,w:c.width/q,h:c.height/q,adv:w/q,pad:p}}
// The letters of a line, each where it stands when they are set together.
const lines={};
function letters(s,size,font){const k=s+size+JSON.stringify(font||0);if(lines[k])return lines[k];const {weight=700,track=-.025,q=1.5}=font||{};mc.font=`${weight} ${size*q}px Inter`;mc.letterSpacing=track*size*q+'px';const w=n=>mc.measureText(s.slice(0,n)).width/q,all=w(s.length),l=[];for(let n=0;n<s.length;n++)if(s[n]!=' '){const e=w(n+1);mc.font=`${weight} ${size*q}px Inter`;l.push({T:text(s[n],size,font),x:e-mc.measureText(s[n]).width/q,n})}return lines[k]={l,all}}
// They spring up one after another, and leave in the same order.
export function title(s,x,y,size,t,i,out=1e9,o={}){if(t<i||t>out+.8)return;const {l,all}=letters(s,size,o.font),st=clamp(.5/s.length,.007,.03),x0=o.center?x-all/2:x;for(const {T,x:lx,n} of l){const d=t-i-n*st;if(d<=0)continue;const k=sp(d,14.5,.6),e=clamp((t-out-n*st*.45)/.3),go=e*e;if(e>=1)continue;img(T,{x:x0+lx-T.pad,y:y+(1-k)*size*.85-go*size*.8},{screen:!o.world,ang:(1-k)*.22-go*.1,a:clamp(d/.15)*(1-e)*(o.a??1)})}return all}
// A number that rolls to its value, digit by digit.
export function counter(s,x,y,size,t,i,out,o={}){if(t<i||t>out+.5)return;const f=o.font,ad=c=>text(c,size,f).adv,D=ad('0'),W=[...s].map(c=>/\d/.test(c)?D:c==' '?size*.24:ad(c)),all=W.reduce((a,b)=>a+b,0),e=ss(0,.3,t-out);let cx=x-all/2;const h=size*1.3;[...s].forEach((c,n)=>{const d=t-i-n*(o.step??.05);if(d>0&&c!=' '){const a=clamp(d/.15)*(1-e),yy=y-e*size*.6;if(/\d/.test(c)){const v=+c-(1-sp(d,o.w??8.5,o.w?1:.82))*(7+n*2),lo=Math.floor(v);for(const m of [lo,lo+1]){const T=text(String(((m%10)+10)%10),size,f);img(T,{x:cx+(D-T.adv)/2-T.pad,y:yy-(v-m)*h},{screen:1,a:a*clamp(1.25-Math.abs(v-m)*1.25),clip:{x:cx-size*.1,y:yy,w:D+size*.2,h,r:0}})}}else{const k=sp(d,14,.6),T=text(c,size,f);img(T,{x:cx-T.pad,y:yy+(1-k)*size*.6},{screen:1,a})}}cx+=W[n]})}
export const load=async u=>{const b=await (await fetch(u)).blob();return createImageBitmap(b,{premultiplyAlpha:'premultiply'})};
export async function views(dir,k){const j=await (await fetch(`ui/${dir}/layers.json`)).text().then(JSON.parse),o={};await Promise.all(Object.entries(j).filter(e=>e[1].file).map(async([n,v])=>{const bmp=await load(`ui/${dir}/${v.file}`);o[n]={bmp,w:bmp.width/k,h:bmp.height/k,r:v.radius,at:v.at,wave:v.wave,caret:v.caret,ring:v.ring,sprites:await Promise.all(v.sprites.map(async s=>{const b=await load(`ui/${dir}/${s.file}`);return{bmp:b,at:s.at,w:s.at[2],h:s.at[3],key:s.key}}))}}));return o}
