# When keys and buttons go down, in seconds of the film. film.js shows them and music.py plays them, so both always agree.
import json,random
R=random.Random(4); T={'type':{},'click':[],'right':[],'enter':[3.5],'tab':[]}
def typed(name,s,a,b):   # nobody types like a clock: a little faster within a word, a little slower between two
    w=[(1.45 if s[i-1:i]==' ' else 1)*R.uniform(.72,1.28) for i in range(len(s))]; k=(b-a)/sum(w[1:]); t=a; L=[]
    for i,x in enumerate(w): t=t+x*k if i else a; L.append(round(t,3))
    T['type'][name]={'s':s,'t':L}
typed('open','Make Windows feel alive.',.55,2.85)
typed('reply','Yes, see you at noon!',31.05,32.75)
typed('q0','18% of 2400',36.1,36.95); typed('q1','5 miles in km',38.35,39.15); typed('q2','how tall is the eiffel tower',40.3,41.65)
T['click']=[19.5]+[21.+i for i in range(7)]+[30.55,33.2,45.0,52.95,64.5,67.25]; T['right']=[62.5]; T['tab']=[68.02,68.5,69,69.5,70,70.5]
json.dump(T,open('times.json','w')); print('ok')
