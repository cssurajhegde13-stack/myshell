<!-- 0.8.1 -->
**MyShell is a desktop shell for Windows 11: one floating bar of glass, one pill that grows into whatever you need, and one look for the windows around it.**
It is built on top of [Smooth](https://github.com/fursonek/smooth) by [fursonek](https://github.com/fursonek) and [contributors](https://github.com/fursonek/smooth/graphs/contributors), with new features.

## In short

A small update that cleans up the round close button.

## Fixed

- No red strip beside the round close button any more when the mouse is above it, as in WhatsApp.
- No red specks in the corner of the window either, as in Paint, Chrome and Calculator.

## Install

1. Download **MyShell.zip** below and unpack it.
2. Start `myshell.exe`. The bar takes the place of the taskbar.
3. To stop, right-click the bar and choose *Quit*. The taskbar comes back at once.

If you have version 0.8.0, MyShell offers this update by itself. If you have 0.7.0 or older, one last time by hand: quit MyShell and replace both files. Your settings are kept. From then on it updates itself.

The program is not signed with a paid certificate, so Windows may show "Windows protected your PC": *More info*, then *Run anyway*.
GitHub built this file from the public code. To verify it: `gh attestation verify MyShell.zip --repo cssurajhegde13-stack/myshell`

## Good to know

MyShell asks GitHub a few times a day whether there is a new version. Nothing is installed by itself, and *Settings → About* switches it off.
This is an early version, developed and tested on one computer with Windows 11 build 26300. Please report problems [here](https://github.com/cssurajhegde13-stack/myshell/issues), not to Smooth.

MyShell is free software under the GNU GPL, version 3, like Smooth.
