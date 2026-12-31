import subprocess,os,sys,json
from concurrent.futures import ThreadPoolExecutor
A=os.path.dirname(os.path.abspath(__file__)).replace('\\','/')+'/'; EX=A+'../smooth/target/fast/myshell.exe'
env=dict(os.environ,MYSHELL_TEST='1',MYSHELL_HOME=A+'home',MYSHELL_PICTURES=(A+'art/web').replace('/','\\'))
def typed(v,s): return [f'{v}:{s[:i]}' for i in range(1,len(s)+1)]
Q=['18% of 2400','5 miles in km','how tall is the eiffel tower']
J={
 'bar':(3,['bar']),
 'pills':(3,['pill-idle','pill-music','pill-music-near','pill-toast','pill-timer:1112','pill-next','pill-code','pill-call','pill-download','pill-reply','kept','pill-light','pill-call','pill-toast']+[f'pill-volume:{i/100:.2f}' for i in range(20,63,3)]),
 'big':(6,['bar','pill-music','pill-timer:1112','pill-next','pill-code','pill-call','pill-download','pill-light']+[f'pill-volume:{i/100:.2f}' for i in range(20,63,3)]),
 'pages':(2,['home','start','quick','weather','call','month','wifi','bluetooth','mixer']),
 'tools':(2,['tool-workspaces-open','tool-notes-open','tool-calculator','tool-clock','tool-calendar','tool-music-timed:1','tool-music','tool-downloads','tool-mail-list','tool-tasks','tool-tasks-numbers','tool-terminal']),
 'more':(2,['settings-look','settings-general','settings-tools','settings-bar','sketch','clips','widget-ai','unread','peek','glance','find','find-question']),
 'menus':(3,['menu-file','menu-more','menu-desktop','menu','ask','ask-file','work','work-two','picks']),
 'bars':(3,['bar-unread','bar-news','bar-kept','bar-card']),
 'new':(3,['group','group-named','group-menu','menu-wifi','menu-device','wifi','wifi-joining','bluetooth','menu-tray','tray-quick','tray-hidden','update','updated','tool-tasks-open','tool-tasks']),
 'newbar':(4,['bar','group-bar','group-onto','tray-bar']),
 'reply':(2,['reply']+typed('reply','Yes, see you at noon!')),
}
for i,q in enumerate(Q): J[f'find{i}']=(2,typed('find',q)); J[f'ask{i}']=(3,['find-bar: ']+typed('find-bar',q))
def go(k):
    s,v=J[k]; r=subprocess.run([EX,'--render','layers',A+'ui/'+k,*v,'dusk',f'scale={s}','face='+A+'art/face.png','cover='+A+'art/cover.png','icon='+A+'art/icon.png'],env=env,capture_output=True,text=True,timeout=110); return k,len(os.listdir(A+'ui/'+k)),r.stderr[:300]
only=sys.argv[1:] or list(J)
with ThreadPoolExecutor(4) as p:
    for r in p.map(go,only): print(*r)
# of the bar while typing only the field is wanted
for i in range(3):
    d=A+f'ui/ask{i}/'
    if f'ask{i}' not in only: continue
    j=json.load(open(d+'layers.json',encoding='utf8',errors='replace')); keep={k:v for k,v in j.items() if k.endswith('/search')}
    want={v['file'] for v in keep.values()}|{'layers.json'}
    for f in os.listdir(d):
        if f not in want: os.remove(d+f)
    json.dump(keep,open(d+'layers.json','w')); print(i,len(keep),list(keep.values())[-1]['at'])
