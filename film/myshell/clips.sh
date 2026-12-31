# clips.sh [folder] : the short clips and still pictures for the page, out of the same film but without its words
cd "$(dirname "$0")"; M=${1:-../../docs/media}; mkdir -p clips
U=http://127.0.0.1:8377/film.html
one(){ bash chrome.sh "$U?plain=1&k=0.6666666667&from=$2&to=$3&out=clips/$1&rate=${4:-2600000}" 110 clips/$1.json && python mux.py "$M/$1.mp4" 0 clips/$1; }
still(){ bash chrome.sh "$U?clean=1&cols=1&type=$3&q=.88&w=$4$5&stills=$2&out=clips/$1" 40 clips/$1; cp clips/$1 "$M/$1"; }
( one pill 422 658; one reply 1032 1311; one glass 2403 2636; one deck 2940 3148; one tiles 3152 3346; one all 3360 3658 3200000 ) &
( one home 6001 6539; one search 1323 1617; one music 1620 1918; one folder 6600 7044 ) & wait
bash poster.sh "$M/poster.jpg"
for s in "pill 9.87" "home 101.6" "reply 20.45" "search 26.6" "music 29.3" "glass 42.5" "folder 113.4" "deck 49.9" "tiles 55.2" "all 60"; do set -- $s; still $1.webp $2 image/webp 1280 "&plain=1"; done
