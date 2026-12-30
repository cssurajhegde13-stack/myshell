# The film about MyShell

72 seconds, 1920 × 1080, 60 pictures a second. Everything is drawn and played by code: MyShell paints its own panels
(`myshell --render layers`), `engine.js` puts them behind a camera and on glass that bends the light, `film.js` says what happens when (`clips.js` does the same for the short ones on the page),
and `music.py` works out every sound, and how loud it is, for the light that dances to it. Nothing is sampled, and there is no music by anybody else in it.

Times in `film.js` and `music.py` are seconds of the film; `clips.js` goes by `SPEED` times faster than its own times. Every picture is drawn several times while
a shutter is open, the more often the further things move, which gives the soft blur of a camera.

You need Git Bash, Python with `numpy`, Chrome and a graphics card that encodes H.264. ffmpeg is not needed.

```sh
cargo build --profile fast -p smooth-shell
cd film/myshell
cp ../../crates/compose/fonts/Inter.ttf .
python server.py &                                                    # serves this folder to Chrome, to this computer only
bash chrome.sh http://127.0.0.1:8377/art.html 40 art/done             # wallpapers, cover, face
python ui.py                                                          # the panels
python music.py && bash chrome.sh "http://127.0.0.1:8377/aac.html?in=music.wav" 30 music.json
bash full.sh                                                          # web.mp4 for the page, master.mp4 to keep
bash clips.sh                                                         # the short ones for docs/
```

A look at single moments takes seconds: `film.html?stills=3,5.4,33&out=a.png`.

What is staged: the camera, the windows and the File Explorer window, the messages, their sender, the song, and effects such as the lens and the light. The panels are the real ones with made-up data.
