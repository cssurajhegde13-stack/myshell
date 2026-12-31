<!-- 0.8.3 -->
**MyShell is a desktop shell for Windows 11: one floating bar of glass, one pill that grows into whatever you need, and one look for the windows around it.**
It is built on top of [Smooth](https://github.com/fursonek/smooth) by [fursonek](https://github.com/fursonek) and [contributors](https://github.com/fursonek/smooth/graphs/contributors), with new features.

## In short

Apps can share one place on the bar, the menus of background icons look like MyShell, and the task manager shows much more.

## New

- **App groups.** Hold an icon of the bar over another one for a moment, and both share one place. Click it to see them, right-click it to open all, rename or ungroup.
- **Menus of background icons** open in the style of MyShell, when *Settings → Appearance → Right-click menu* is on. Where a menu cannot be read, the original one is shown. Apps that run as administrator keep their own.
- **Hide icons of background apps** that you never need, and show them again from the same list.
- **Right-click a Wi-Fi network or a Bluetooth device** to connect or disconnect it, to forget a network (it asks first), or to open its settings.
- **Task manager:** it opens instead of the one of Windows from Start and from the search too. It shows each process of a program, has efficiency mode, a list of the services of Windows, and *Run new task*. A switch in the settings brings back the one of Windows.
- **The search of MyShell opens instead of the search box of Windows**, however that was called for. *Settings → Shortcuts → Windows’ search box* switches this off.

## Improved

- Wi-Fi says "Connecting…" as soon as you click a network, and both lists notice sooner when it has worked.
- Lists scroll in one movement when you keep turning the wheel.
- An app that takes long to open does not start a second time when you click again.

## Fixed

- The keyboard no longer stays with an invisible window of a program that runs as administrator.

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
