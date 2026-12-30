<!-- 0.8.2 -->
**MyShell is a desktop shell for Windows 11: one floating bar of glass, one pill that grows into whatever you need, and one look for the windows around it.**
It is built on top of [Smooth](https://github.com/fursonek/smooth) by [fursonek](https://github.com/fursonek) and [contributors](https://github.com/fursonek/smooth/graphs/contributors), with new features.

## In short

Closing a window looks right now: the round buttons stay round until the window is gone.

## Improved

- A window that you close with its round button fades away with the round buttons on it. The square ones of Windows are not seen any more. Programs that answer very slowly keep their own buttons, and those that run as administrator may still show theirs while they close.
- The window behind keeps its round buttons when it gets more room.
- Programs that answer slowly no longer hold up the round buttons of all other windows.

## Fixed

- The round close button turns red again after a window was made full screen with its round button.
- It also turns red at the very edge of a full screen, in File Explorer too.
- No square light below the round buttons to minimise and to close.

## Install

1. Download **MyShell.zip** below and unpack it.
2. Start `myshell.exe`. The bar takes the place of the taskbar.
3. To stop, right-click the bar and choose *Quit*. The taskbar comes back at once.

If you have version 0.8.0 or newer, MyShell offers this update by itself. If you have 0.7.0 or older, one last time by hand: quit MyShell and replace both files. Your settings are kept. From then on it updates itself.

The program is not signed with a paid certificate, so Windows may show "Windows protected your PC": *More info*, then *Run anyway*.
GitHub built this file from the public code. To verify it: `gh attestation verify MyShell.zip --repo cssurajhegde13-stack/myshell`

## Good to know

MyShell asks GitHub a few times a day whether there is a new version. Nothing is installed by itself, and *Settings → About* switches it off.
This is an early version, developed and tested on one computer with Windows 11 build 26300. Please report problems [here](https://github.com/cssurajhegde13-stack/myshell/issues), not to Smooth.

MyShell is free software under the GNU GPL, version 3, like Smooth.
