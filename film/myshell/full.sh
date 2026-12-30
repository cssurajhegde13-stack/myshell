# full.sh : the whole film, two halves at a time, small for the page (web.mp4) and large to keep (master.mp4)
cd "$(dirname "$0")"
R=${1:-2900000,14000000}
rm -f a0.* a1.* b0.* b1.* music.aac music.json
bash chrome.sh "http://127.0.0.1:8377/aac.html?in=music.wav" 60 music.json
bash chrome.sh "http://127.0.0.1:8377/film.html?from=0&to=2760&out=a&rate=$R" 560 a1.json & bash chrome.sh "http://127.0.0.1:8377/film.html?from=2760&to=5520&out=b&rate=$R" 560 b1.json & wait
python mux.py web.mp4 1 a0 b0; python mux.py master.mp4 1 a1 b1
