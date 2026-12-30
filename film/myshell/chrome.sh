# chrome.sh url seconds donefile
rm -f "$3"; P="$(pwd -W)/profile-$$"
"/c/Program Files/Google/Chrome/Application/chrome.exe" --headless=new --user-data-dir="$P" --no-first-run --no-default-browser-check --disable-extensions --disable-sync --disable-background-networking --enable-gpu --use-angle=d3d11 --force_high_performance_gpu --autoplay-policy=no-user-gesture-required --enable-logging=stderr --v=0 --window-size=1920,1080 --remote-debugging-port=0 "$1" 2>"log-$$.txt" & c=$!
for i in $(seq 1 $(($2*2))); do [ -s "$3" ] && break; grep -q "CONSOLE.*\(rror\|FAIL\)" "log-$$.txt" && break; sleep .5; done; sleep .5
grep CONSOLE "log-$$.txt" | cut -c1-600 | head -8; kill $c 2>/dev/null; wait $c 2>/dev/null; sleep .5; rm -rf "$P" "log-$$.txt" 2>/dev/null; [ -s "$3" ] && echo "done: $3" || echo "NOT done"
