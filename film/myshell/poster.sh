# poster.sh out.jpg : the picture in front of the film (poster.html), 1920 x 1080
cd "$(dirname "$0")"; P="$(pwd -W)/profile-poster"; mkdir -p clips; rm -f clips/poster.png
"/c/Program Files/Google/Chrome/Application/chrome.exe" --headless=new --user-data-dir="$P" --no-first-run --disable-extensions --disable-sync --disable-background-networking --hide-scrollbars --window-size=1920,1080 --virtual-time-budget=15000 --screenshot="$(pwd -W)/clips/poster.png" http://127.0.0.1:8377/poster.html 2>/dev/null; rm -rf "$P"
bash chrome.sh "http://127.0.0.1:8377/poster.html?jpg=clips/poster.png&out=clips/poster.jpg" 30 clips/poster.jpg && [ -n "$1" ] && cp clips/poster.jpg "$1"
