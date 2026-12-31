# forx.sh : the film with its thumbnail as the very first frame, since X takes that one as the picture in front
cd "$(dirname "$0")"
bash chrome.sh "http://127.0.0.1:8377/cover.html?from=0&to=120&out=c1&rate=14000000&cover=clips/poster.jpg" 80 c1.json
python - <<'P'
import json
m=json.load(open('a1.json')); assert m['keys'][120]; d=open('a1.h264','rb').read()[sum(m['sizes'][:120]):]
open('d1.h264','wb').write(d); json.dump({**m,'sizes':m['sizes'][120:],'keys':m['keys'][120:]},open('d1.json','w'))
P
python mux.py x.mp4 1 c1 d1 b1
