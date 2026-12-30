**MyShell is a desktop shell for Windows 11: one floating bar of glass, one pill that grows into whatever you need, and one look for the windows around it.**
It is built on top of [Smooth](https://github.com/fursonek/smooth) by [fursonek](https://github.com/fursonek) and [contributors](https://github.com/fursonek/smooth/graphs/contributors), with new features. Thank you for the foundation.

[Website](https://cssurajhegde13-stack.github.io/myshell/) · [Film (92 seconds)](https://cssurajhegde13-stack.github.io/myshell/#film) · [What MyShell adds to Smooth](https://github.com/cssurajhegde13-stack/myshell#what-myshell-adds)

## Highlights

**The rest of Windows, in the same style** (*Settings → Appearance*, off by default)
- Windows Settings, Notepad, Paint, Photos, the Snipping Tool, the Terminal and older boxes become black and round, in the letters of MyShell.
- File Explorer gets a round tab, address bar, search box and buttons to go with its glass.
- Round buttons to minimise, maximise and close, and black title bars, in the programs that allow it.
- Our own right-click menu on the desktop, on files and on folders. Hold Ctrl for the one of Windows.

**Questions and files as panels**
- Simple question boxes, copying, moving, deleting, *File In Use* and *Replace or Skip* appear as MyShell panels. Whatever is not fully understood is given back to Windows.

**Messages**
- A new message opens in a pill of its own next to the music, for ten seconds, and then rests there as an icon. The icons are stacked, with one number for all messages.
- App icons on the bar and in Start show how many messages wait.
- A message that an app repeats is no longer announced twice.

**Bar and quick settings**
- Sliders for the space between icons and for the shade of the bar.
- Bluetooth headphones and speakers connect and disconnect from their list.

## Fixes

- Folder windows open without a stutter, a grey flash or a white edge.
- A Bluetooth device that comes and goes is announced once.
- An Explorer process that ends normally is no longer mistaken for a crash.

## Install

1. Download **MyShell.zip** below and unpack it.
2. Start `myshell.exe`. The bar takes the place of the taskbar.
3. To stop, right-click the bar and choose *Quit*. The taskbar comes back at once.

If you already use MyShell, quit it first and replace both files. Your settings are kept.

The program is not signed with a paid certificate, so Windows may show "Windows protected your PC": *More info*, then *Run anyway*.
GitHub built this file from the public code. To verify it: `gh attestation verify MyShell.zip --repo cssurajhegde13-stack/myshell`

## Good to know

This is an early version, developed and tested on one computer with Windows 11 build 26300. To restyle other programs, MyShell loads a small library of its own into them once you switch that on; a large update of Windows may break this part.
Please report problems [here](https://github.com/cssurajhegde13-stack/myshell/issues), not to Smooth.

MyShell is free software under the GNU GPL, version 3, like Smooth.
