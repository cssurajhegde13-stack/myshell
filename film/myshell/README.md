# The film about MyShell

92 seconds, 1920 × 1080, 60 pictures a second. Everything is drawn and played by code: MyShell paints its own panels
(`myshell --render layers`), `engine.js` puts them behind a camera and on glass that bends the light, `film.js` says what happens when,
and `music.py` works out every sound, and how loud it is, for the light that dances to it. Nothing is sampled, and there is no music by anybody else in it. The keys and the clicks of the mouse are sounds of their own, and the music makes room for them.

Times in `film.js` and `music.py` are seconds of the film, at 120 beats a minute. Every picture is drawn several times while
a shutter is open, the more often the further things move, which gives the soft blur of a camera.

You need Git Bash, Python with `numpy`, Chrome and a graphics card that encodes H.264. ffmpeg is not needed.

```sh
cargo build --profile fast -p smooth-shell
cd film/myshell
cp ../../crates/compose/fonts/Inter.ttf .
python server.py &                                                    # serves this folder to Chrome, to this computer only
bash chrome.sh http://127.0.0.1:8377/art.html 40 art/done             # wallpapers, cover, face
python ui.py                                                          # the panels
python times.py                                                       # when each key and click is
python music.py && bash chrome.sh "http://127.0.0.1:8377/aac.html?in=music.wav" 30 music.json
bash full.sh                                                          # web.mp4 for the page, master.mp4 to keep
bash clips.sh                                                         # the short ones for docs/, from the same film without its words, and the picture in front of it (poster.html)
```

A look at single moments takes seconds: `bash look.sh a 3,5.4,33` makes `a.png`. `hear.py` measures the music, and `check.html?v=web.mp4&t=3,5.4&out=c` the finished film.

What is staged: the camera, the windows and the File Explorer window, the messages, their sender, the song and its words, and effects such as the lens and the light. The panels are the real ones with made-up data.
