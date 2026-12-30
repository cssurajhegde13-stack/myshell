# MyShell

**[See the page and the film](https://cssurajhegde13-stack.github.io/myshell/)**: what it does, in 72 seconds.

[![The name MyShell above its floating bar of glass](docs/media/poster.jpg)](https://cssurajhegde13-stack.github.io/myshell/#film)

**[Download MyShell.zip](https://github.com/cssurajhegde13-stack/myshell/releases/latest/download/MyShell.zip)** for Windows 11 (64-bit), unpack it and double-click `myshell.exe`.
Windows may warn you, because MyShell is not signed with a paid certificate: *More info*, then *Run anyway*. You can also [build it yourself](#build).

**This is a changed version of [Smooth](https://github.com/fursonek/smooth) 0.6.0 by fursonek and contributors.** Changes began on 29 December 2026.
Like Smooth, it is free software under the [GNU GPL, version 3](LICENSE); `motion`, `shapes` and `compose` stay under MIT or Apache 2.0.

What is different so far:

- its own name, program file (`myshell.exe`), settings folder (`%LOCALAPPDATA%\MyShell`, or `MYSHELL_HOME`) and entries in Windows, so it does not touch an installed Smooth;
- it does not look for updates, because those would be Smooth's;
- it remembers which apps are open and where, and offers to bring them back after the next sign-in (*Settings → General*, or `myshell --reopen`);
- the glass can be clear (*Settings → Appearance → Background*): what is behind it is seen as it is, and only the edge bends the light; liquid, like the glass on an iPhone: hardly blurred, with an edge that works like a lens, and one slider from clear to tinted; or frosted: softly blurred, in livelier colours, with a bright edge;
- answering notifications in the pill, for apps whose notifications take a reply, and mail from a connected Gmail mailbox (over smtp.gmail.com), which is told about as it comes in; the latest message stays in the pill until it is dealt with or something newer begins, and pointing at a message, there or in a list, shows all of it; and they show in Start, Home and the tools too when one of those is open;
- a search field on the bar: it answers sums, units, money, the time and the weather anywhere, finds apps, settings and files on the whole PC by name (and in your own folders by what is written in them), and only then asks the internet (Wikipedia and Open-Meteo; *Settings → Search → Go on online* turns that off). What looks like a password, a number or an address is not sent;
- the folder windows of File Explorer can be made of glass too (*Settings → Appearance → File Explorer*, with a tint of its own; dark mode only): liquid, with the same lens at the edge as the bar; frosted; or clear, with light that runs together at the edge.
- the mouse pointer can have another look in all programs (*Settings → Appearance → Mouse pointer*); quitting MyShell brings back the usual one.
- the AI limits show the 5-hour and the weekly one side by side, and each account has a choice of what is on the bar (*Settings → AI limits*).

**About the glass in File Explorer.** Windows has no setting for it, so MyShell loads a small library of its own (`myshell_pane.dll`, `crates/pane`) into Explorer.
This is an exception to what is said about other programs below, and it is off until you switch it on. No file of Windows is changed. If Explorer crashes, it switches itself off.
A big update of Windows may break it. How it is done was learnt from two [Windhawk mods](https://github.com/ramensoftware/windhawk-mods): *Windows 11 File Explorer Styler* by m417z (GPL-3.0) and *Translucent Windows* by Undisputed00x.

<a id="build"></a>`cargo build -p smooth-shell -p smooth-pane --profile fast` builds `target\fast\myshell.exe` and `target\fast\myshell_pane.dll`, which belongs next to it. The crates keep their names, so that changes to Smooth can be merged.
Everything below is the original description of Smooth.

---

<p align="center"><img src="docs/images/banner.webp" width="100%" alt="The bar over three wallpapers: its glass takes their colours while the pill shows music, a message and the volume"></p>
<h1 align="center">Smooth</h1>
<p align="center">A shell for Windows 11: a floating bar of glass islands, and one pill that grows into whatever you need.</p>
<p align="center"><a href="https://github.com/fursonek/smooth/releases/latest">Download</a> · <a href="https://discord.gg/ypYdthMUR6">Discord</a> · <a href="CHANGELOG.md">What is new</a></p>

![Dark theme: quick settings, home panel and Start above the bar](docs/images/dark.jpg)

Smooth takes the place of the taskbar, the Start menu, Alt+Tab and the quick settings. It is one native program
written in Rust, drawn by the compositor that Windows itself uses. No browser engine, no background service, no account.

> **State: 0.6, early.** It runs, and it is careful with your taskbar, but it is young, so expect
> rough edges. `smooth --try` starts it next to the normal taskbar and changes nothing.

<p align="center"><a href="https://discord.gg/ypYdthMUR6"><img src="docs/images/discord.webp" width="100%" alt="Join us on Discord: get help, show your desktop, talk to the people who build it"></a></p>

### Added in MyShell

- Tools inside the dock: the pill opens into them, and a line of buttons goes from Home to workspaces, notes, a calculator, alarms and a stopwatch, a calendar with bills, music with lyrics (lrclib.net, off by default), downloads (browsers and Steam), and mail (Gmail, iCloud and other IMAP mailboxes; the password is in the Windows vault)
- Windows that share the screen, six styles of Alt+Tab, the mouse wheel over an app for its own volume
- Unread messages by pointing: at an app on the bar, open or not, for what it has to say, and at the pill for all of them, with buttons to answer. A dot marks the apps that have some
- Calls in the pill: microphone, sound, devices, hang up
- Ready-made looks and a picture behind the panels
- Drawing on a screenshot in the open pill: pen, highlighter, arrow, box, text, and squares over what nobody should see
- Copying the words out of a picture or a part of the screen, with the text recognition of Windows; nothing leaves the computer
- Stay awake: the computer does not fall asleep for one hour, four hours, or until it is switched off
- **Task manager** (also Ctrl + Shift + Esc): everything that runs, with its use of processor, memory, disk and graphics card; the last minute of the whole PC as charts; and what starts with Windows. To find, to end or to switch off. What runs with more rights than MyShell is shown, but only the Task Manager of Windows, one click away, can end it
- **Ask**: a chat with Claude Code or Codex, if one of them is installed
- **News** for your country and a small **terminal**
- **Units and money** in search and in the calculator, a **world clock**, **Join** for online meetings
- **Focus** puts distracting apps and sites away while its timer runs
- **Tidy** copied text, sets of apps as **buttons on the bar**, batteries of wireless devices, 17 ready-made looks

Screenshot tools, Stay awake and everything from the task manager on were inspired by [Pilune](https://github.com/JunnDung/pilune) (GPL-3.0).

The letters of the look "Dusk" are [Inter](https://github.com/rsms/inter) (SIL Open Font License 1.1) and its icons are [Lucide](https://github.com/lucide-icons/lucide) (ISC, parts MIT). Both fonts come unchanged, with their licences next to them in `crates/compose/fonts`.

## What it does

**The bar** has one island per thing: apps, date and weather, memory, processor, disks, network, AI plan limits, GitHub
activity, screen time, wallpaper. Drag islands and apps to reorder them. Icons grow under the pointer, windows show live
previews that can be dragged to where the window should go, a program that wants you turns amber. It appears on every
screen, at the bottom or at the top, and always in the middle, whatever is on it. It can hide by itself, always or only
while a window reaches it: touch the edge of the screen and it comes out from under the pointer, spreading to both
sides.

Hover over a player on the bar to play, pause or skip tracks from its window preview. Smooth shows the controls the
player offers to Windows when it can match the app to a single media session. Turn off *Settings → Home panel → Music*
to hide these controls.

**It answers to the touch.** Icons give way when pressed and hop when they open something, until its window is there. Buttons
light up from the point of the click, islands rise to meet the pointer. There is a calm style without the bounces, and
three speeds.

**The pill** in the middle shows what matters now: the music with a live sound wave, a running timer, the next event, a
notification, a volume change, a microphone or camera in use, a login code to copy. Click it and it becomes the home panel:

- player with seeking, timer and focus mode;
- stash: the last things you copied, and files you dropped on the pill, ready to be dragged out again into any program;
- to-do list, notifications, calendar. “Dentist at 3 pm tomorrow” is enough to add an event.

**What you copied** opens with <kbd>Win</kbd>+<kbd>V</kbd>: texts, links, colours, files, and pictures you can actually see.
Type to search, arrows to choose, and <kbd>Enter</kbd> puts it right where you were typing. What you use often can be kept for good.

**A screenshot** flies into the pill and waits there for a few seconds. Drag it straight into a chat or a folder, or point at it for a
closer look and draw on it. If you do nothing, it goes away by itself, and is in the list if you need it later.

![The clipboard list and a screenshot in the pill](docs/images/clipboard.jpg)

**Start and search** open with the Windows key: apps, Steam games, settings, files, sums, a few words with a meaning
of their own (`timer 10`, `yt lo-fi`, `gh rust`), and the web. A right click on an app pins it, runs it as administrator, shows where
its file is, or uninstalls it.

**Alt+Tab** shows live windows. Type to filter, press a number to jump, Delete to close.

**AI plan limits** of all your accounts are one small mark on the bar, a ring for each that empties as the plan is used,
quiet until little is left. A click shows how much of every limit is left, when it starts over, and whether it will last at
this pace. The numbers come from what other programs keep on your computer: [T3 Code](https://github.com/pingdotgg/t3code)
(every account you use in it), the Claude app, Claude Code, Codex, or [any file or address of your own](#limits-from-anywhere).

**Agents.** If you let several of them work in T3 Code, the pill can tell you when one is done, has a question or needs your
permission, and a click opens that thread. Off until you switch it on under *Notifications*.

**Quick settings** hold Wi-Fi, Bluetooth, sound output, a volume for every app, brightness (external monitors too), power
mode, colour picker, night light, and the icons other programs keep in the notification area.

![Light theme: weather, home panel and Start](docs/images/light.jpg)

Colours follow the wallpaper. There is a dark and a light theme, keyboard control everywhere, names and values for screen readers,
and no movement when Windows is told to show no animations.

**Languages:** English, Čeština, Deutsch, Español, Français, Italiano, Magyar, Polski, Português, Tiếng Việt, Türkçe, Русский, 日本語,
简体中文, 繁體中文 and 한국어. Smooth follows the display language of Windows, or the one you choose under *Settings → General*. A better word
or another language is [a small change](CONTRIBUTING.md#languages).

| Keys | |
|---|---|
| <kbd>Win</kbd> or <kbd>Ctrl</kbd>+<kbd>Esc</kbd> | Start and search |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | that app on the bar; with <kbd>Shift</kbd> a new window |
| <kbd>Win</kbd>+<kbd>A</kbd> | quick settings |
| <kbd>Win</kbd>+<kbd>N</kbd> | notifications in the home panel |
| <kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>V</kbd> | volume of each app, and where the sound goes |
| <kbd>Win</kbd>+<kbd>B</kbd> | focus the first notification-area icon in quick settings. Use the arrows to choose one and <kbd>Shift</kbd>+<kbd>F10</kbd> or the Menu key to open its menu |
| <kbd>Win</kbd>+<kbd>V</kbd> | what you copied; <kbd>Ctrl</kbd>+<kbd>Enter</kbd> copies it without pasting, <kbd>Ctrl</kbd>+<kbd>P</kbd> keeps it, <kbd>Ctrl</kbd>+<kbd>Tab</kbd> shows only pictures, texts or files |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | windows |
| middle click on an app | new window by default. Turn on *Settings → Bar → Apps → Middle-click to close an app* to close all its windows instead |
| drag a window's preview | move the window there, also to another screen; <kbd>Esc</kbd> puts it back |
| right click | menu; <kbd>Shift</kbd>+right click on a notification-area icon to pin it, unpin it or end its program |

Each of these can be handed back to Windows in the settings.

Turn on *Settings → Bar → Floating panels* to open Start, search, quick settings and other panels above the bar without moving its icons.
If the bar is at the top, panels open below it. Turn the switch off to let the islands expand again.

To show the bar on the main monitor alone, turn off *Settings → Bar → On every screen*. With a bar on every screen, *Open apps* below it chooses
whether each shows all open apps or only those with a window on that screen.

Turn on *Settings → Bar → Islands → Show desktop* for a button in the corner that works like <kbd>Win</kbd>+<kbd>D</kbd>.
Click it to show the desktop and click again to bring your windows back. Drag it along the bar to move it.

To keep a notification-area icon on the bar, open quick settings and choose *Pin icons* beside *In the background*.
You can also use *Settings → Bar → Tray icons*. Pinned icons appear together while their apps are running.
Drag the group to move it. When space runs out, select the count to see the rest in quick settings.

## Your taskbar always comes back

Replacing a part of the system is only acceptable if it can never leave you without one.

- What the taskbar was like is written down **before** it is hidden.
- A second, tiny process waits for the first. When Smooth quits, crashes or is killed, even together with its process tree, that one
  puts the taskbar back. After a crash it also starts Smooth again, unless it had been running for less than a minute.
- No system file is touched, nothing is injected into other programs, no administrator rights are needed.
- If all else fails: `smooth --restore`.

## Getting it

Download `smooth.exe` from the [latest release](https://github.com/fursonek/smooth/releases/latest). It is one file:

```
smooth.exe --try        beside the Windows taskbar, no keys taken
smooth.exe              the real thing
smooth.exe --install    copies it to your programs, with a shortcut
```

The file is not signed, so Windows may warn about it the first time. To build it yourself, get [Rust](https://rustup.rs) and the
Visual Studio C++ build tools, and run `cargo build --release`; the program is then in `target\release`.

`--quit` ends it, and `--uninstall` (or *Installed apps* in Windows) removes it, with everything it added elsewhere. Settings, to-dos and the rest live in
`%LOCALAPPDATA%\Smooth`; `config.toml` can be edited by hand. They are only deleted if you say so.

Needs Windows 11 on x64. So far it has run on one build of Windows, 26300.

**Updates** come from inside. When there is a new version, the pill says so; a click shows what is new, and *Update now* brings
it. Smooth is back within a second or two, with the timer still running. If the new version does not start, the old one takes its place
again. Nothing is installed without that click, and *Settings → About* has a switch to stop looking.

## What it costs

Release build, Ryzen 7 9800X3D, Radeon RX 7900 XTX, Windows 11 build 26300, December 2026:

| | |
|---|---|
| Program file | 4.2 MB, nothing beside it |
| From starting it to seeing the bar | 120–150 ms |
| Private memory, one 1080p screen | 25 MB; 36 MB after Start has shown its apps |
| Private memory, three screens | 37 MB |
| Processor while nothing is touched | 0.4–0.9 % of one core (of sixteen), with the memory, processor and disk islands on |
| The guard process | under 1 MB |

The interface sleeps between events, and the compositor moves things at the refresh rate of each screen without it. Processor
time at rest comes from reading the load for the islands every two seconds, and from the sound wave while music plays.

## Privacy

There is no telemetry and no account. One thing is on from the start, and can be switched off under *Settings → About*: a few times a
day Smooth asks GitHub whether there is a new version. GitHub sees what it sees of every visitor, an address and the name of the program. Everything
else talks to the network only once you switch it on:

| | |
|---|---|
| New versions | nothing about you or your computer, to [GitHub](https://github.com/fursonek/smooth/releases) |
| Weather | what you type to find your town, then its coordinates, to [Open-Meteo](https://open-meteo.com) |
| GitHub activity | your public contributions page, once you enter a user name |
| Calendars | the `.ics` addresses you add |
| AI plan limits | the `https://` addresses you add, if any |
| News | the country of your Windows and the topic, to Google News, while you open that panel |
| Exchange rates | nothing but the request for the whole list, to [frankfurter.dev](https://frankfurter.dev), when you type an amount of money |
| Ask | your question, through Claude Code or Codex as you have set it up |

Login codes are found by looking at notifications on your computer, stay there, and are never written to the disk unless you
pin one. The clipboard list, pictures included, is a folder on your computer and nothing else. It can be switched off, and
leaves out what password managers mark as private. AI plan limits come from files T3 Code, the Claude app and Codex keep on
your computer and from the status line of Claude Code, which you can connect and disconnect in the settings; Smooth never
signs in anywhere for them. The pictures of people in notifications come from the list of notifications Windows keeps, which
is only read while the home panel, the pill or login codes need it.

## Limits from anywhere

*Settings → AI limits → Something else* takes the path of a JSON file or an `https://` address. Whatever can write this
can put a limit on the bar:

```json
{
  "name": "Budget",
  "windows": [{ "label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200 }]
}
```

`used` is a percentage unless there is an `of`. `resets_at` is a date or Unix seconds, `minutes` is how long the limit runs; both
may be left out. For several accounts, give a list of these, or `{"accounts": [...]}`. The file is read again every few minutes.

## Known limits

- Virtual desktops and Win+Tab stay with Windows.
- Night light and casting have no public interface, so those tiles open the page Windows has for them.
- While a program that runs as administrator is in front, Windows keeps its keys from normal programs, so the Windows key and
  Alt+Tab behave as usual there.
- Some parts have only been tested with made-up data, because the computer they were written on does not have the hardware:
  battery, laptop brightness, joining a Wi-Fi network.
- Not tried at all: touch screens, input method editors, games in exclusive full screen, ARM64.

## The code

| | |
|---|---|
| [`crates/motion`](crates/motion) | springs that can be interrupted at any moment |
| [`crates/shapes`](crates/shapes) | colours, palettes from a wallpaper, rectangles |
| [`crates/compose`](crates/compose) | glass, shadows, text and springs on the Windows compositor |
| [`crates/core`](crates/core) | everything decided without asking Windows; fully unit-tested |
| [`crates/platform`](crates/platform) | windows, sound, media, notifications, network, taskbar |
| [`crates/shell`](crates/shell) | the program |

[docs/DESIGN.md](docs/DESIGN.md) explains how it works and why. [CONTRIBUTING.md](CONTRIBUTING.md) says how to change it.
The film and the banner above are code too: see [`film`](film).

## Licence

The program is free software under the [GNU GPL, version 3](LICENSE). `motion`, `shapes` and `compose` can be used in anything, under
MIT or Apache 2.0. Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0.

Smooth is an independent project, not affiliated with or endorsed by Microsoft. Windows is a trademark of Microsoft.
