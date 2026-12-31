<p align="center"><a href="https://cssurajhegde13-stack.github.io/myshell/#film"><img src="docs/media/poster.jpg" width="100%" alt="Bye-bye, boring taskbar: the floating glass bar of MyShell, with the clock, a song and apps"></a></p>
<h1 align="center">MyShell</h1>
<p align="center">A desktop shell for Windows 11, made of glass.<br>One floating bar, one pill that grows into whatever you need, and one look for the windows around it.</p>
<p align="center"><b>Built on top of <a href="https://github.com/fursonek/smooth">Smooth</a> by fursonek and contributors, with new features.</b></p>
<p align="center">
<a href="https://github.com/cssurajhegde13-stack/myshell/releases/latest/download/MyShell.zip"><b>Download</b></a> ·
<a href="https://cssurajhegde13-stack.github.io/myshell/">Website</a> ·
<a href="https://cssurajhegde13-stack.github.io/myshell/#film">Film (70 seconds)</a> ·
<a href="https://github.com/cssurajhegde13-stack/myshell/releases">Releases</a>
</p>

MyShell takes the place of the taskbar, the Start menu, Alt+Tab and the quick settings. It is one native program written in Rust and drawn by the
compositor that Windows itself uses: no browser engine, no account, no administrator rights.

> **State: 0.7, early.** It has been developed and tested on one computer with Windows 11 build 26300. Expect rough edges.
> `myshell --try` starts it next to the normal taskbar and takes nothing over.

## Built on Smooth

MyShell is a modified version of **[Smooth](https://github.com/fursonek/smooth) 0.6.0**, an open-source shell for Windows 11 created by
**[fursonek](https://github.com/fursonek)** and its [contributors](https://github.com/fursonek/smooth/graphs/contributors). The foundation is their work, and MyShell would not exist without it:

- the bar of glass islands, the pill and its home panel, Start and search, live Alt+Tab, the clipboard list and quick settings;
- the glass, the springs behind every movement and the text engine (`compose`, `motion`, `shapes`);
- the guard process that always brings the Windows taskbar back.

If you like MyShell, please give [Smooth](https://github.com/fursonek/smooth) a star too. Its original description is kept in [docs/SMOOTH.md](docs/SMOOTH.md).
MyShell is an independent project: problems with it belong in [its own issues](https://github.com/cssurajhegde13-stack/myshell/issues), not in Smooth's.
Changes began on 29 December 2026.

## What MyShell adds

| | |
|---|---|
| ![The pill opened into Home](docs/media/home.webp) | ![A reply is typed in the pill](docs/media/reply.webp) |
| ![A question answered above the bar](docs/media/search.webp) | ![The player with its lyrics](docs/media/music.webp) |
| ![A folder window made of glass](docs/media/folder.webp) | ![Windows dealt like cards](docs/media/deck.webp) |

### The pill and the bar

- **Tools inside the pill.** Notes, calculator, alarms and stopwatch, calendar, music with lyrics, downloads, mail, workspaces, news, a terminal and a task manager that can take the place of the one of Windows open in place, not in windows of their own.
- **Ask it anything.** The search field on the bar answers sums, units, money, the time and the weather anywhere, then finds apps, settings and files on the whole PC. Only what is left goes to Wikipedia, and that can be switched off.
- **Music with synced lyrics**, lit up word by word. The words come from [LRCLIB](https://lrclib.net) (off by default). Where a source only knows the time of a line, the time of each word is estimated.
- **App groups.** Hold an icon of the bar over another one, and both share one place.
- **AI limits** with the 5-hour and the weekly window side by side, and **Ask**, a chat through an installed Claude Code or Codex.
- **Screenshots** to draw on, to black out, and to copy text from; **Stay awake**; volume and brightness; Bluetooth devices that connect with a click.

### Messages

- **Answer in the pill**, wherever the app lets Windows take a reply, and to mail from a connected mailbox.
- **A pill of its own.** While music or a timer is showing, messages open beside it, and then rest there as stacked icons with one number.
- **Counts on the apps**, and all unread messages by pointing at an app, a message or the pill.
- **Calls** with microphone, sound, devices and hang up.

### The glass

- **Liquid**, with an edge that works like a lens and one slider from clear to tinted; **deep**, **frosted** and **clear** as well.
- 17 ready-made looks, mouse pointers for all programs, and a spacing and shade of its own for the bar.

### The rest of Windows, in the same style

Everything here is a switch under *Settings → Appearance*. All but the question boxes are off at first.

- **File Explorer** made of glass, with round tabs, address bar and buttons.
- **Windows Settings, Notepad, Paint, Photos, Snipping Tool, Terminal** and older boxes of Windows: black, round and in the same letters.
- **Round window buttons and black title bars** in the programs that allow it.
- **Right-click menus** on the desktop, on files and on folders (hold <kbd>Ctrl</kbd> for the one of Windows), and those of the icons of background apps.
- **Question, copy and delete boxes** as panels. The real box stays open behind them and is answered with its own buttons.

### Windows

- Six styles of **Alt+Tab**, one of them a deck of cards.
- **Tiling** without gaps, and **workspaces** that open sets of apps and pages in their places.

## Install

1. Download [MyShell.zip](https://github.com/cssurajhegde13-stack/myshell/releases/latest/download/MyShell.zip) and unpack it.
2. Start `myshell.exe`. The bar takes the place of the taskbar.
3. To stop, right-click the bar and choose *Quit*. The taskbar comes back at once.

The program is not signed with a paid certificate, so Windows may show "Windows protected your PC". If you trust it, choose *More info*, then *Run anyway*.
Every release is built by GitHub from the public code and can be verified:

```
gh attestation verify MyShell.zip --repo cssurajhegde13-stack/myshell
```

| Command | |
|---|---|
| `myshell --try` | runs beside the Windows taskbar |
| `myshell --install` | copies itself to your programs, with a shortcut |
| `myshell --uninstall` | removes it again |
| `myshell --restore` | brings the Windows taskbar back, whatever happened |

Settings live in `%LOCALAPPDATA%\MyShell`. MyShell has its own name, folder and entries in Windows, so it does not touch an installed Smooth.

**Updates** come from inside. MyShell asks GitHub a few times a day whether there is a new version; *Settings → About* switches that off. When there is one, the pill says so, a click shows what is new, improved, fixed or removed, and *Update now* installs it. Nothing is installed by itself. The download is checked against the published checksum, and the version before comes back if the new one does not start. Versions up to 0.7.0 cannot do this yet and have to be replaced by hand once.

<a id="build"></a>
### Build from source

You need [Rust](https://rustup.rs) and the Visual Studio C++ build tools.

```
git clone https://github.com/cssurajhegde13-stack/myshell.git
cd myshell
cargo build --profile fast -p smooth-shell -p smooth-pane
target\fast\myshell.exe --try
```

The crates keep the names they have in Smooth, so that its changes can be merged. How it works inside is described in [docs/DESIGN.md](docs/DESIGN.md).

## Good to know

**Changing the look of other programs.** Windows offers no setting for the style of File Explorer, its Settings app or Notepad. If you switch it on, MyShell loads a small library
of its own (`myshell_pane.dll`, [`crates/pane`](crates/pane)) into those programs. No file of Windows is changed. If one of them crashes soon after, MyShell leaves it alone and tells you.
A large update of Windows may break this part. This differs from Smooth, which loads nothing into other programs.

**Privacy.** There is no telemetry and no account. MyShell talks to the network only for updates and for what you use:

| | |
|---|---|
| Updates | the request for the list of releases, to GitHub, a few times a day, unless you switch it off |
| Weather | the town you typed, then its coordinates, to [Open-Meteo](https://open-meteo.com) |
| Search | a question the computer cannot answer, to Wikipedia. What looks like a password, a number or an address is not sent. *Settings → Search → Go on online* turns it off |
| Lyrics | title, artist and length of the song, to [LRCLIB](https://lrclib.net), once you switch them on |
| Exchange rates | the request for the whole list, to [Frankfurter](https://frankfurter.dev), when you type an amount of money |
| News | the country of your Windows and the topic, to Google News, while you open that panel |
| Mail | your own mail server, once you connect a mailbox. The password is kept in the Windows vault |
| Ask | your question, through Claude Code or Codex as you have set it up |
| Calendars, GitHub activity, limits | the addresses or the user name you add |

**Known limits.** Programs that draw their whole window themselves keep their own look. The library is loaded only into the programs named above, never into Windows Security, sign-in windows or games.

## Credits

- **[Smooth](https://github.com/fursonek/smooth)** by fursonek and contributors (GPL-3.0): the shell MyShell is built on.
- [Pilune](https://github.com/JunnDung/pilune) (GPL-3.0): inspired the screenshot tools, Stay awake, the task manager, Ask, news, terminal, units, Focus and Tidy.
- [Windhawk mods](https://github.com/ramensoftware/windhawk-mods) (GPL-3.0): *Windows 11 File Explorer Styler* by m417z and *Translucent Windows* by Undisputed00x showed how File Explorer can be made of glass.
- [Inter](https://github.com/rsms/inter) (SIL Open Font License 1.1) and [Lucide](https://github.com/lucide-icons/lucide) (ISC, parts MIT): letters and icons, unchanged, with their licences in [`crates/compose/fonts`](crates/compose/fonts).
- Weather data by [Open-Meteo](https://open-meteo.com) (CC BY 4.0), exchange rates by [Frankfurter](https://frankfurter.dev), lyrics by [LRCLIB](https://lrclib.net).

## Licence

Like Smooth, MyShell is free software under the [GNU GPL, version 3](LICENSE). The crates `motion`, `shapes` and `compose` can also be used under MIT or Apache 2.0. It comes without any warranty.

MyShell is not affiliated with or endorsed by Microsoft. Windows is a trademark of Microsoft.
