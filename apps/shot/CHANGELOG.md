# Talis Shot

## 0.2.3

### Fixes

- On Linux, the outline of a box or an ellipse closes: it no longer has a notch in one corner or a cut on one side.
- On Linux, the tip under the mouse has the size of what the marker paints.
- On Linux, the lines on screen have round ends and corners, as in the saved picture.
- On Linux, a monitor turned on its side has its width and height as seen.

## 0.2.2

### Fixes

- On Linux, an area can be chosen from the very edges of the screen: they no longer act as if resizing a window.
- On Linux with KDE, the top left corner can be used while capturing, without the overview of desktops opening.
- On Linux, choosing, moving and resizing an area goes on from one monitor to another, and ends where it is let go.
- On Linux, the cursor shows when the area can be resized or moved.


### Features

- The installer asks whether to put an icon in the tray (off unless chosen), and it can be changed later.
- On Windows, saving asks with the window of Talis Files if it is installed (0.4.2 or later).
- On Linux, a new option in the installer and the settings, off by default: stay in the background to open at once.
- On Linux, "Save as…" beside Save (`Ctrl+Shift+S`), with the window of Talis Files (0.4.2 or later):
  PNG, JPG, WebP or BMP.

### Fixes

- Security: an update is only installed if its signature names that version.
- On Linux with KDE, it opens in much less time: the screen is taken directly from KWin.
- On Linux, a picture of the whole screen is no longer left in your pictures folder each time it opens.
- On Linux, Save puts the picture in your folder of pictures, whatever it is called, and names it with your local time.

## 0.2.0

### Features

- **New marks**: ellipse, numbered circles (outlined or filled, with the number in the color you choose), filled boxes,
  pixelate and blur. They replace Cover, whose job a filled box does.
- A row under the toolbar with what the tool in hand can set: outlined or filled, the color of the numbers, and what
  the wheel changes (size, or strength as a percentage).
- **Linux (in progress).** Runs on KDE Plasma with Wayland, with the same marks. One selection over every monitor, that
  can cross them and be moved between them. Print Screen is taken from whichever program has it, and given back.
- **Start with Windows** is a switch in the menu of the icon next to the clock, and on Linux the options are in
  **Settings**: no need to run the installer again.

## 0.1.6

### Features

- The capture shortcut can be changed, from the menu of the icon next to the clock.
- Text takes emoji, in color, from the Windows panel (`Win` + `.`).
- Closing a capture with something drawn on it asks first.
- A hand cursor over everything that can be pressed.

### Fixes

- After sharing by QR, the capture no longer stays behind the taskbar or other windows.
- An update no longer closes a capture you are working on: it installs after you finish.
- Spanish texts are now neutral, without voseo.

## 0.1.5

### Changes

- The program's properties say its name, version and publisher.

## 0.1.4

### Features

- Follows the suite's theme and accent color.

## 0.1.3

### Features

- Updates by itself when it starts, and from **Update** in its tray menu.

## 0.1.2

### Features

- Share a capture by QR (`Ctrl+Shift+S`).

## 0.1.1

### Fixes

- The installer no longer points to Settings, which Talis Shot does not have.

## 0.1.0

First release: screenshots you can draw on, with arrows, boxes, text and covering what must not be seen.
