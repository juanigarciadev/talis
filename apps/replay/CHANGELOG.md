# Talis Replay

## 0.3.1

### Fixes

- "Show in folder" of a clip selects it, not only opens its folder, and the file manager comes to the front.

## 0.3.0

### Features

- Several screens can be recorded at once, side by side as they are on the desk. Which ones is chosen in the
  settings (Windows and Linux). On Linux the system asks for permission when one not shared before is chosen.
- On Windows, a saved clip sounds with the same soft note as on Linux.

### Fixes

- On Linux, the shortcuts work when the recorder was opened from Talis Files' launcher or from a terminal.
- On Linux, a monitor turned on its side is listed and recorded with its width and height as seen.

## 0.2.0

### Features

- Talis Replay on Linux: the recorder with its tray icon, global shortcuts and on-screen card; the same clip
  library, editor and settings as on Windows; PC, Discord and microphone as separate tracks; it starts over if the
  capture stops. `--setup` installs it.
- Recordings can have their own quality, resolution and frames a second, apart from the clips (Windows and Linux).
- The installer asks whether to put an icon in the tray (off unless chosen), and it can be changed later.
- Editor: a triangle under the line of the position, to drag it; a click on the timeline pictures goes there too.
- Editor: "Save copy" asks for the name, with one proposed and selected; Enter saves.
- Editor: the cut goes by tenths of a second and reaches the very end of the clip. Cutting the start
  compresses the picture again, so that the copy begins exactly there.
- The list of clips and the settings have a scroll bar.
- Clips under a megabyte show their size in KB instead of "0 MB".
- Pictures have rounded corners, and the buttons of a clip are easier to see under the mouse.

### Fixes

- Security: an update is only installed if its signature names that version, so an older release cannot be passed off
  as a new one.
- On Linux, a still picture takes far less memory and disk (variable bitrate).

## 0.1.5

- Fixed: the window could close by itself when opening a clip.
- A problem in the window is now written to the log, to be able to report it.

## 0.1.4

- Fixed: taking a sound out of a clip could also take out others. Only the first of the remaining sounds was kept.
- Each sound (PC, Discord, microphone) has its own volume in the editor, from 0 to 200%, and you hear the result before saving.

## 0.1.3

- New editor: "Cut" and "Edit audio" are now one, "Edit".
  - A much larger video that plays with its sound before saving, with its own volume.
  - The selected part can be dragged along the clip.
  - Each source of sound (PC, Discord, microphone) has its switch, and you hear the result before saving.
  - One "Save copy" applies the cut and the sound together.
- A click anywhere on a clip's card plays it, and the card lights up under the mouse.
- Right click on a clip opens its menu, which now also copies the clip as it is and renames it.
- The copy for Discord is now "Compress for Discord", with its size limit, and its message goes away by itself.
- The whole line under a picture can be clicked to rename.
- Long buffer lengths take much less memory: the sound waits compressed.
- The optional shortcuts have a button to turn them off, and the second one says the memory it adds.
- Icons are centered in their buttons.

## 0.1.2

- A minimized window gives back the memory it is not using.

## 0.1.1

- With a newer version out, the window shows a button to update, also while the program has been open for days.

## 0.1.0

First version.

- Keeps the last seconds of the screen in memory and saves them with Ctrl+Alt+S, encoded by the graphics card.
- A second shortcut for another length, and recordings that can be paused.
- Any monitor, also a turned one or one on a graphics card that cannot encode.
- A blinking red dot on the icon next to the clock while recording; a click on it stops.
- PC sound, Discord and microphone, kept in separate tracks.
- Library with search, rename, cut, copy for Discord, selection of several clips and an optional space limit.
- Buttons to save the last seconds and to record.
