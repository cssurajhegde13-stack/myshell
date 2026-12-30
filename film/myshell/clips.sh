# clips.sh [folder] : the short clips and still pictures for the page, out of the same film but without its words
cd "$(dirname "$0")"; M=${1:-../../docs/media}; mkdir -p clips
U=http://127.0.0.1:8377/film.html
seg(){ bash chrome.sh "$U?plain=1&k=0.6666666667&from=$2&to=$3&out=clips/$1&rate=${4:-2600000}" 70 clips/$1.json; }
one(){ seg $1 $2 $3 $4 && python mux.py "$M/$1.mp4" 0 clips/$1; }
still(){ bash chrome.sh "$U?clean=1&cols=1&type=$3&q=.88&w=$4$5&stills=$2&out=clips/$1" 40 clips/$1; cp clips/$1 "$M/$1"; }
( one pill 780 1134; one reply 1755 2034; one glass 3125 3522; one deck 4080 4288; one all 4500 4884 3200000 ) &
( one home 1141 1679; seg s1 2160 2242; seg s2 2295 2374; seg s3 2412 2578; python mux.py "$M/search.mp4" 0 clips/s1 clips/s2 clips/s3; one music 2700 3112; one folder 3600 4044; one tiles 4292 4486 ) & wait
still poster.jpg 6.4 image/jpeg 1920
for s in "pill 17.3" "home 20.6" "reply 32.5" "search 39.3" "music 48.2" "glass 56" "folder 63.4" "deck 68.9" "tiles 74.2" "all 79"; do set -- $s; still $1.webp $2 image/webp 1280 "&plain=1"; done
