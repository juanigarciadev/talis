# Talis Replay

Save what just happened on screen. It keeps the last seconds in memory and writes them to an MP4 when you press
**Ctrl+Alt+S**. The graphics card does the encoding.

**[Download](https://github.com/juanigarciadev/talis/releases/download/replay-v0.2.0/TalisReplay-Setup.exe)**

Windows and [Linux](#linux). Part of the [Talis suite](../../README.md).

<p align="center"><img alt="The library: six clips with their length and size" src="docs/library.png" width="600"></p>

## Fix the sound after the clip

PC sound, Discord and microphone are kept as separate tracks. In a clip, **⋯ → Edit** sets the volume of each one or switches off what you do not
want, lets you hear the result and saves a copy: the original stays, and the picture is copied without loss. Players hear everything mixed,
and a video editor also finds each track. Discord gets its own track when it is open while you record.

## Capture

- Save 30 s to 5 min, with a second shortcut for another length.
- Recordings can use the quality of the clips or their own quality, resolution and frames a second.
- **Icon in the tray** is chosen when installing and changed in Settings.
- **Ctrl+Alt+R** starts and stops a longer recording, which can be paused. What is paused is left out of the video
  and the sound.
- While recording, the icon next to the clock shows a blinking red dot, and a click on it stops the recording.
  Windows hides new icons behind the arrow: drag it out once to keep it in sight.
- On PCs with several monitors, choose which one to record, also one that is turned or plugged into the
  processor's own graphics.

## Library

- The last seconds can be saved, and a recording started, paused and finished, from the top of the window.
- A click on a clip plays it; right click or **⋯** edits, copies, renames, deletes or compresses it for Discord.
- The editor plays the clip with its sound while you cut it and choose what is heard.
- Search by name or game.
- Select several clips to copy or delete them at once: drag over them, Ctrl+click or Shift+click. Ctrl+A takes
  all of them, Esc clears and Delete removes.
- An optional limit for the space clips take; the oldest go to the Recycle Bin.

Windows 10 version 2004 and later, with a graphics card that encodes H.264.

## Linux

Tried on KDE Plasma with Wayland. `./TalisReplay-linux-x86_64 --setup` installs it for your user, or take the `.deb`,
`.rpm` or AppImage. It needs GStreamer with its VA-API and PipeWire plugins, `ffmpeg`, `wl-clipboard`, a desktop with the screen sharing
portal (KDE Plasma is where it has been tried) and a graphics card that encodes H.264 or AV1 through VA-API
([packages](../../CONTRIBUTING.md#on-linux)). The desktop asks once which screen to record.

**Pending, and it matters**

- [ ] A folder for each game, and the choice of encoding effort.
- [ ] With AMD cards that only encode AV1 through VA-API, a 1080p video comes out 1082 lines tall. H.264 (on Fedora,
  `mesa-va-drivers-freeworld` from RPM Fusion) should avoid it; not verified.
- [ ] Desktops other than KDE Plasma.
