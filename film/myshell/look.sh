# look.sh name times [cols] [width]: moments of the film on one sheet
bash chrome.sh "http://127.0.0.1:8377/film.html?cols=${3:-4}&w=${4:-480}&stills=$2&out=$1.png" 50 $1.png
