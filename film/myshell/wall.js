// The wallpaper of the film: folds of satin, lit from above.
export const WALL=`
uniform vec3 pal[6]; uniform float wt;
float ht(vec2 p){
  vec2 q=p; q+=.22*vec2(sin(p.y*2.1+wt*.23),sin(p.x*1.7-wt*.19)); q+=.10*vec2(sin(q.y*4.3-wt*.17+1.),sin(q.x*3.9+wt*.21+2.));
  float v=q.y*1.15+.42*sin(q.x*1.35+.6)-.25*q.x;
  return .55*sin(v*5.2)+.22*sin(v*11.7+q.x*1.4)+.07*sin(v*27.+q.x*3.);
}
vec3 ramp(float v){v=clamp(v,0.,1.)*5.;int i=int(min(floor(v),4.));return mix(pal[i],pal[i+1],smoothstep(0.,1.,v-float(i)));}
vec3 wall(vec2 p){
  float e=.0015,h=ht(p); vec3 n=normalize(vec3((h-ht(p+vec2(e,0.)))/e,(h-ht(p+vec2(0.,e)))/e,5.2));
  float l=clamp(dot(n,normalize(vec3(-.45,-.75,.62))),0.,1.), s=pow(clamp(dot(n,normalize(vec3(-.3,-.55,.95))),0.,1.),26.);
  float v=.16+.5*l*l+.16*h+.16*sin(p.x*1.1+p.y*.7+.4);
  vec3 c=ramp(v*(.72+.38*smoothstep(1.3,.1,p.y))); c+=pal[5]*s*.34; c*=mix(.55,1.05,smoothstep(-1.1,.9,h+l));
  return c;
}`;
const hx=s=>[1,3,5].map(i=>parseInt(s.substr(i,2),16)/255);
export const PAL=Object.fromEntries(Object.entries({
 dusk:['#070a1e','#152764','#2f55c9','#7f6fe6','#f08fa6','#ffd9b8'],
 sea:['#03121f','#063a5c','#0c78a8','#2fb9d0','#8fe6dc','#f1fff6'],
 ember:['#16060f','#551233','#b52f45','#ee6b45','#ffb066','#fff0c9'],
 violet:['#0b0620','#2b1566','#5a32c4','#9a5cf0','#e39bff','#ffe9ff'],
 forest:['#04140f','#0b4035','#13806a','#4fc08d','#c3e88d','#fdffe0'],
 night:['#02030a','#080f2a','#14265e','#2c4aa3','#6e86dd','#d5dcff'],
}).map(([k,v])=>[k,v.map(hx).flat()]));
// Running colours: five that move, and one that waits at the foot of the picture.
export const MESH=Object.fromEntries(Object.entries({
 grey:['#3b3e46','#4b4f58','#2f3239','#555a64','#41454e','#26282e'],
 night:['#1a0f4a','#0d1c5c','#2a1070','#0a2a66','#3d1468','#070720'],
 candy:['#ff2f7d','#ff7a35','#c02bff','#ff4a63','#ff9a2e','#8a1fd8'],
 ocean:['#0091ff','#1f4dff','#00c2c7','#5a46ff','#00a3e8','#0a2fb8'],
 grape:['#7a2cff','#e0189f','#4b38ff','#ff4fa8','#9d4bff','#3716a8'],
 lime:['#00b75c','#5fc92e','#00a99a','#9ed01f','#00c08a','#046a63'],
 sunset:['#ff4a3a','#ff8a1f','#e01f7c','#ffa53a','#ff5a8f','#a3177a'],
 sky:['#2d7bff','#16b6ff','#8a5cff','#00c8e0','#5b6bff','#1b3fd0'],
 berry:['#e3145f','#ff5b4a','#8d1fe0','#ff2f94','#ff7d52','#4a0f8f'],
 aurora:['#00a887','#1f6bff','#00c47a','#7a3cff','#12b5c9','#0a2b6e'],
}).map(([k,v])=>[k,v.map(hx).flat()]));
