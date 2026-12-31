# When every scene is seen, and when keys and buttons go down in it. film.js shows them and music.py plays them, so both always agree.
# The scenes keep a time of their own: those of shell.js count from 0 to 82, those of news.js from 0 to 14.
import json,random
R=random.Random(4)
def typed(s,a,b):   # nobody types like a clock: a little faster within a word, a little slower between two
    w=[(1.45 if s[i-1:i]==' ' else 1)*R.uniform(.72,1.28) for i in range(len(s))]; k=(b-a)/sum(w[1:]); t=a; L=[]
    for i,x in enumerate(w): t=t+x*k if i else a; L.append(round(t,3))
    return {'s':s,'t':L}
typed('Make Windows feel alive.',.55,2.85)
shell={'reply':typed('Yes, see you at noon!',31.05,32.75),'q0':typed('18% of 2400',36.1,36.95)}; typed('5 miles in km',38.35,39.15); shell['q2']=typed('how tall is the eiffel tower',40.3,41.3)
TABS=[68.02,68.5,69,69.5,70,70.5]
news={'name':{'s':'Work','t':[3.0,3.12,3.22,3.35]}}
# From when, which scene, where in its own time it starts, and how fast it goes
FILM=[[0,'before',0,1],[2,'alive',2,1],[4,'name',4,1],[6,'walk',12,1],[7,'states',13,1.5],[11,'home',19,1],[13,'groups',0,1],[17,'reply',29.05,1],[22,'search0',36,1],[24.5,'search1',40.2,1],[27,'player',45,1],[32,'icons',4,1],[34,'wifi',6,1],[36,'tasks',8,1],[40,'lens',52,1.6],[44,'folder',60,1],[46,'folder',64.75,1],[49,'deck',68,1],[56,'bento',75,1],[61,'update',12,1],[63,'end',63,1]]
# After the film: two longer scenes, only for the short clips of the page (clips.sh)
MORE=[[100,'home',19,1],[102,'tools',21,1],[110,'folder',60,1]]
def at(n,x,k=0): s=[c for c in FILM if c[1]==n][k]; return round(s[0]+(x-s[2])/s[3],3)
def move(o,n): return {'s':o['s'],'t':[at(n,x) for x in o['t']]}
T={'type':{'name':move(news['name'],'groups'),'reply':move(shell['reply'],'reply'),'q0':move(shell['q0'],'search0'),'q2':move(shell['q2'],'search1')},
 'click':[2.,at('home',19.5),at('groups',.5),at('groups',2.5),at('reply',30.55),at('reply',33.2),27.,at('icons',5.75),at('wifi',7.25),at('tasks',11),at('lens',52.95),at('folder',67.25,1),at('update',13)],
 'right':[at('icons',4.5),at('wifi',6.5)],'enter':[at('search0',37.35),at('search1',41.4)],'tab':[at('deck',x) for x in TABS]}
for n,v in(('scenes',FILM+MORE),('times',T),('times-shell',{'type':shell,'tab':TABS}),('times-news',{'type':news})): json.dump(v,open(n+'.json','w'))
print('ok')
