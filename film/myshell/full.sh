# full.sh : the whole film, two halves at a time, small for the page (web.mp4) and large to keep (master.mp4)
cd "$(dirname "$0")"
R=3400000,14000000
bash chrome.sh "http://127.0.0.1:8377/film.html?from=0&to=3000&out=a&rate=$R" 280 a1.json & bash chrome.sh "http://127.0.0.1:8377/film.html?from=3000&to=6075&out=b&rate=$R" 280 b1.json & wait
python mux.py web.mp4 1 a0 b0; python mux.py master.mp4 1 a1 b1
