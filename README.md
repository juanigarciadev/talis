<p align="center">
  <b>English</b> |
  <a href="README.es.md">Español</a>
</p>

<img alt="Talis: small, fast desktop programs written in Rust, with one calm look shared by all of them" src="docs/banner.svg" width="100%">

<p align="center">
  <b>Small, fast desktop programs written in Rust,<br>with one calm look shared by all of them.</b><br>
  No accounts, no ads, nothing sent anywhere. MIT licensed, every line here to read.
</p>

<p align="center">
  <img alt="Windows 10 and later" src="https://img.shields.io/badge/Windows-10_and_later-3d3d44?labelColor=232326">
  <a href="#linux"><img alt="Linux, KDE Plasma" src="https://img.shields.io/badge/Linux-KDE_Plasma-3d3d44?labelColor=232326"></a>
  <img alt="Written in Rust" src="https://img.shields.io/badge/Rust-GPUI-3d3d44?labelColor=232326">
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-3d3d44?labelColor=232326"></a>
</p>

<p align="center">
  <a href="https://github.com/juanigarciadev/talis/releases/download/hub-v0.3.1/Talis.exe"><img alt="Download Talis, the portable hub" src="https://img.shields.io/badge/Download_Talis-0A64C8?style=for-the-badge&logo=windows11&logoColor=white"></a>
</p>

<p align="center">
  <a href="#programs">Programs</a> |
  <a href="#installing">Installing</a> |
  <a href="#linux">Linux</a> |
  <a href="#building-from-source">Building</a> |
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

## Programs

| Program | What it is | Windows | Linux | Get it |
|---|---|:-:|:-:|:-:|
| **[Talis Files](apps/files/README.md)** | A file explorer to replace Windows Explorer, with tabs, previews, instant search and a launcher. | Yes | Yes | **[Windows](https://github.com/juanigarciadev/talis/releases/download/files-v0.4.2/TalisFiles-Setup.exe)**<br>**[Linux](#portable-and-linux-downloads)** |
| **[Talis Replay](apps/replay/README.md)** | Saves what just happened on screen, with PC, Discord and microphone on [separate tracks](#talis-replay-fix-the-sound-after-the-clip). | Yes | Yes | **[Windows](https://github.com/juanigarciadev/talis/releases/download/replay-v0.2.0/TalisReplay-Setup.exe)**<br>**[Linux](#portable-and-linux-downloads)** |
| **[Talis Notes](apps/notes/README.md)** | Notes in markdown or plain text, as ordinary files, with links between them. | Yes | Yes | **[Windows](https://github.com/juanigarciadev/talis/releases/download/notes-v0.1.2/TalisNotes-Setup.exe)**<br>**[Linux](#portable-and-linux-downloads)** |
| **[Talis Shot](apps/shot/README.md)** | Screenshots you can draw on: arrows, boxes, numbered circles, text, pixelate and blur. | Yes | Yes | **[Windows](https://github.com/juanigarciadev/talis/releases/download/shot-v0.2.2/TalisShot-Setup.exe)**<br>**[Linux](#portable-and-linux-downloads)** |

Windows 10 or later (Replay needs version 2004 and a graphics card that encodes H.264). Linux is tried on KDE Plasma
with Wayland: [what works there](#linux). Each name opens the program's own README.

**Want several?** [Talis](apps/hub/README.md) is one portable program that installs and updates all of them.

<table>
  <tr>
    <td width="33%" valign="top">
      <b>Calm and consistent</b><br>
      One look for the whole suite: the same colors, type and motion, with a dark theme you can make as deep as black.
    </td>
    <td width="33%" valign="top">
      <b>Yours to change</b><br>
      Menus, toolbar, layout, shortcuts and colors are settings, and what settings cannot do lives in plain files.
    </td>
    <td width="33%" valign="top">
      <b>Honest about trust</b><br>
      Signed releases, updates that roll back if they fail, and a problem report that shows you everything before it goes anywhere.
    </td>
  </tr>
</table>

## Talis Files

<img alt="Talis Files in the dark theme, showing a folder in the details list" src="docs/files-list.png" width="100%">

<sub>Talis Files with its default dark theme (Settings, Appearance, lets you choose a lighter or a blacker one).</sub>

<div align="center">

<table>
  <tr>
    <td align="center" valign="top" width="25%"><h3>9×</h3>faster to open a folder, kept running in the background<br><sub>31 ms, Explorer: 279 ms (2.2× from scratch: 125 ms)</sub></td>
    <td align="center" valign="top" width="25%"><h3>7×</h3>faster to show the folder, ready to use<br><sub>72 ms in the background, Explorer: 526 ms (2.6× from scratch: 199 ms)</sub></td>
    <td align="center" valign="top" width="25%"><h3>8.2×</h3>faster copying 10,000 small files<br><sub>1.9 s, Explorer's engine: 15.5 s</sub></td>
    <td align="center" valign="top" width="25%"><h3>5 to 45 ms</h3>to search 1.3 million names<br><sub>the index loads in 57 ms</sub></td>
  </tr>
</table>

</div>

<img alt="Copying 10,000 small files from C: to D:, in seconds: robocopy with 16 threads 1.89, Talis Files 1.89, Copy-Item 4.35, robocopy 4.86, the Windows Explorer engine 15.46" src="docs/copy.svg" width="100%">

<details>
<summary><b>Every measurement, and how it was taken</b></summary>

Windows 10 on a Ryzen 5 5600G, one run of each at a time and nothing else working. Memory in use: 57 to 65 MB, and
about 42 MB while it waits in the background.

| Time until the window of a folder is visible (median of 10) | Talis Files |
|---|--:|
| From scratch (a new process each time) | 125 ms (2.2× faster than Explorer) |
| Kept running in the background (optional) | **31 ms** (9× faster than Explorer) |
| Windows Explorer, always running | 279 ms |

| Time until the list stops changing, "ready to use" (median of 8) | Talis Files |
|---|--:|
| From scratch | 199 ms (2.6× faster than Explorer) |
| Kept running in the background (optional) | **72 ms** (7× faster than Explorer) |
| Windows Explorer, always running | 526 ms |


| Copying from C: to D: (an NVMe SSD) | Talis Files | Explorer's engine | robocopy | robocopy, 16 threads | PowerShell Copy-Item |
|---|--:|--:|--:|--:|--:|
| 10,000 small files (40 MB) | **1.89 s** | 15.46 s (8.2×) | 4.86 s (2.6×) | 1.89 s | 4.35 s (2.3×) |
| 100 files of 20 MB (2 GB) | **3.74 s** | 4.07 s (1.1×) | 3.81 s | 3.65 s | 3.83 s |
| One 2 GB file | **0.86 s** | 0.98 s (1.1×) | 1.02 s | 0.99 s | 0.87 s |

Median of three runs, with the files already in Windows' cache. The number in brackets is how many times slower that
tool was than Talis Files. "Explorer's engine" is what Explorer uses to copy, driven through Windows' own shell object
instead of the window. Both tables were taken with the current version, the same way for the three: from the moment of launching, until the
window exists (first table) and until what it shows stops changing (second table, found by capturing the window over and
over, with a resolution of about 25 ms).

An honest reading: with big files every tool is limited by the disk, so they tie. With many small files Talis Files
copies several at once and matches robocopy with 16 threads. Before that was added (it copied one file at a time) the
same test took 3.98 s, twice as long. The speed of one big file or a few is the disk's, and no program improves it.

You can repeat it: `TALIS_BENCH_SRC` and `TALIS_BENCH_DST` set to two folders, then
`cargo test --release -p talis-files copy_speed -- --ignored --nocapture`.

</details>

<details>
<summary><b>More of Talis Files</b></summary>

<img alt="Settings, Appearance: the theme, three levels of the dark theme and the accent color" src="docs/files-appearance.png" width="100%">

<sub>Settings, Appearance: light, dark or the system's, three levels of the dark one, and an accent color for the whole suite.</sub>

<p align="center"><img alt="Talis Launcher searching for fi: Firefox and other installed programs" src="docs/launcher.png" width="520"></p>

<sub>Talis Launcher (`Win+Alt+Space`): programs, files and Windows settings from one box.</sub>

</details>

## Talis Replay: fix the sound after the clip

A great play with someone talking over it, or your own microphone picking up what it should not: with most of the
sound mixed into one, the clip is lost. Replay keeps **PC sound, Discord and your microphone as separate tracks**, so
you decide what is heard **after** saving.

1. Press **Ctrl+Alt+S** to keep the last seconds.
2. In the clip, open **⋯ → Edit** and set the volume of each sound or switch off what you do not want: PC sound, Discord, microphone. You hear the
   result as you go, and can cut the clip in the same place.
3. **Save copy.** The original stays as it was, and the picture is copied as it is, with no loss of quality.

The clip plays anywhere with everything mixed, and a video editor also finds each track on its own. Separate tracks
are on by default; Discord gets its own when it is open while you record.

<p align="center"><img alt="Talis Replay's library: six clips with their length and size" src="apps/replay/docs/library.png" width="600"></p>

It also records on demand with pause, compresses a clip to fit in Discord, and records any of your monitors. More in [its README](apps/replay/README.md).

<div align="center">

<table>
  <tr>
    <td align="center" valign="top" width="33%"><h3>0.3%</h3>of the processor while it records<br><sub>a 1080p screen at 60 frames a second</sub></td>
    <td align="center" valign="top" width="33%"><h3>120 MB</h3>of memory<br><sub>keeping the last 30 seconds ready to save</sub></td>
    <td align="center" valign="top" width="33%"><h3>3</h3>sounds kept apart<br><sub>PC, Discord and microphone</sub></td>
  </tr>
</table>

<sub>Measured on Linux, with a Ryzen 5 5600G and a Radeon RX 7600; the graphics card does the encoding.</sub>

</div>

## Talis Notes: notes that stay yours

Notes in markdown or plain text, kept as ordinary files in your documents: no database and no format of its own. Search,
`#tags`, today's note, links between notes and a graph of them. More in [its README](apps/notes/README.md).

<p align="center"><img alt="Talis Notes' first screen: search, tags and the recent notes" src="apps/notes/docs/home.png" width="600"></p>

<div align="center">

<table>
  <tr>
    <td align="center" valign="top" width="50%"><h3>119 ms</h3>to open its window<br><sub>from launching it</sub></td>
    <td align="center" valign="top" width="50%"><h3>56 MB</h3>of memory<br><sub>with its first screen open</sub></td>
  </tr>
</table>

<sub>Measured on Linux, with a Ryzen 5 5600G.</sub>

</div>

## Talis Shot: draw on your screenshots

Press **Print Screen**, choose the area, mark it up and paste it wherever you want: no window to open. Arrows, boxes,
ellipses, numbered circles, text, a marker, and pixelating or blurring what must not be seen. More in
[its README](apps/shot/README.md).

<p align="center"><img alt="A selected area with a handwritten WOW, a marker, a curve, an arrow, a box, numbers, a pixelated key and the toolbar" src="apps/shot/docs/capture.png" width="720"></p>

<div align="center">

<table>
  <tr>
    <td align="center" valign="top" width="50%"><h3>66 MB</h3>of memory while you select<br><sub>on one 1280×800 screen</sub></td>
    <td align="center" valign="top" width="50%"><h3>0</h3>processes between captures<br><sub>the key starts it, and it ends with the capture</sub></td>
  </tr>
</table>

<sub>Measured on Linux, with a Ryzen 5 5600G. On Windows it stays next to the clock.</sub>

</div>

## Installing

1. **Download** the program you want from the [table](#programs): on Windows it is the installer of its newest version, and on Linux pick the
   file for your system [below](#portable-and-linux-downloads).
2. Run it, choose your options and press **Install**. Each option can be changed later from inside the program (its
   Settings, or the menu of its icon). One of them is **Icon in the tray**, off unless you choose it.

The installers are not code-signed yet, so Windows or your antivirus may warn you the first time: **More info → Run
anyway**. Each release links to its [VirusTotal](https://www.virustotal.com) scan. Programs update themselves and are
removed from *Installed apps*. Older versions are in [Releases](https://github.com/juanigarciadev/talis/releases).
All of them speak English, or Spanish when the system is in Spanish.

> [!IMPORTANT]
> **Get Talis only from this repository's [Releases](https://github.com/juanigarciadev/talis/releases).** An installer
> offered anywhere else is not from this project. Every release file is signed, and the programs only install an
> update whose signature checks out.

### Portable and Linux downloads

The same programs without an installer: the `.zip` of Windows runs from any folder and touches nothing else. On Linux, the
program alone installs for your user with `./TalisFiles-linux-x86_64 --setup` (no administrator rights) and is what the
programs update from; the `.tar.gz` is the same with its icon and entry; the `.deb` and `.rpm` are system packages (Debian and Ubuntu, Fedora) and the AppImage
runs on any distribution. Every file is signed, like the installers.

| Program | Windows (portable) | Linux (program alone) | Linux (portable) | Debian and Ubuntu | Fedora | Any distribution |
|---|---|---|---|---|---|---|
| **Talis Files** | [.zip](https://github.com/juanigarciadev/talis/releases/download/files-v0.4.2/TalisFiles-0.4.2-windows-portable.zip) | [TalisFiles-linux-x86_64](https://github.com/juanigarciadev/talis/releases/download/files-v0.4.2/TalisFiles-linux-x86_64) | [.tar.gz](https://github.com/juanigarciadev/talis/releases/download/files-v0.4.2/TalisFiles-0.4.2-linux-x86_64.tar.gz) | [.deb](https://github.com/juanigarciadev/talis/releases/download/files-v0.4.2/talis-files_0.4.2_amd64.deb) | [.rpm](https://github.com/juanigarciadev/talis/releases/download/files-v0.4.2/talis-files-0.4.2-1.x86_64.rpm) | [AppImage](https://github.com/juanigarciadev/talis/releases/download/files-v0.4.2/TalisFiles-0.4.2-x86_64.AppImage) |
| **Talis Replay** | [.zip](https://github.com/juanigarciadev/talis/releases/download/replay-v0.2.0/TalisReplay-0.2.0-windows-portable.zip) | [TalisReplay-linux-x86_64](https://github.com/juanigarciadev/talis/releases/download/replay-v0.2.0/TalisReplay-linux-x86_64) | [.tar.gz](https://github.com/juanigarciadev/talis/releases/download/replay-v0.2.0/TalisReplay-0.2.0-linux-x86_64.tar.gz) | [.deb](https://github.com/juanigarciadev/talis/releases/download/replay-v0.2.0/talis-replay_0.2.0_amd64.deb) | [.rpm](https://github.com/juanigarciadev/talis/releases/download/replay-v0.2.0/talis-replay-0.2.0-1.x86_64.rpm) | [AppImage](https://github.com/juanigarciadev/talis/releases/download/replay-v0.2.0/TalisReplay-0.2.0-x86_64.AppImage) |
| **Talis Notes** | [.zip](https://github.com/juanigarciadev/talis/releases/download/notes-v0.1.2/TalisNotes-0.1.2-windows-portable.zip) | [TalisNotes-linux-x86_64](https://github.com/juanigarciadev/talis/releases/download/notes-v0.1.2/TalisNotes-linux-x86_64) | [.tar.gz](https://github.com/juanigarciadev/talis/releases/download/notes-v0.1.2/TalisNotes-0.1.2-linux-x86_64.tar.gz) | [.deb](https://github.com/juanigarciadev/talis/releases/download/notes-v0.1.2/talis-notes_0.1.2_amd64.deb) | [.rpm](https://github.com/juanigarciadev/talis/releases/download/notes-v0.1.2/talis-notes-0.1.2-1.x86_64.rpm) | [AppImage](https://github.com/juanigarciadev/talis/releases/download/notes-v0.1.2/TalisNotes-0.1.2-x86_64.AppImage) |
| **Talis Shot** | [.zip](https://github.com/juanigarciadev/talis/releases/download/shot-v0.2.2/TalisShot-0.2.2-windows-portable.zip) | [TalisShot-linux-x86_64](https://github.com/juanigarciadev/talis/releases/download/shot-v0.2.2/TalisShot-linux-x86_64) | [.tar.gz](https://github.com/juanigarciadev/talis/releases/download/shot-v0.2.2/TalisShot-0.2.2-linux-x86_64.tar.gz) | [.deb](https://github.com/juanigarciadev/talis/releases/download/shot-v0.2.2/talis-shot_0.2.2_amd64.deb) | [.rpm](https://github.com/juanigarciadev/talis/releases/download/shot-v0.2.2/talis-shot-0.2.2-1.x86_64.rpm) | [AppImage](https://github.com/juanigarciadev/talis/releases/download/shot-v0.2.2/TalisShot-0.2.2-x86_64.AppImage) |
| **Talis** | [.zip](https://github.com/juanigarciadev/talis/releases/download/hub-v0.3.1/Talis-0.3.1-windows-portable.zip) | [Talis-linux-x86_64](https://github.com/juanigarciadev/talis/releases/download/hub-v0.3.1/Talis-linux-x86_64) | [.tar.gz](https://github.com/juanigarciadev/talis/releases/download/hub-v0.3.1/Talis-0.3.1-linux-x86_64.tar.gz) | [.deb](https://github.com/juanigarciadev/talis/releases/download/hub-v0.3.1/talis_0.3.1_amd64.deb) | [.rpm](https://github.com/juanigarciadev/talis/releases/download/hub-v0.3.1/talis-0.3.1-1.x86_64.rpm) | [AppImage](https://github.com/juanigarciadev/talis/releases/download/hub-v0.3.1/Talis-0.3.1-x86_64.AppImage) |

### Checking your installer

<details>
<summary><b>How to check that a file is the one published here</b></summary>

Right now this repository is the **only** place where Talis can be downloaded. An installer offered anywhere
else is not from this project.

To make sure an installer is the one published here, run this in PowerShell:

```powershell
Get-FileHash .\TalisFiles-Setup.exe
```

The `Hash` it prints must be the `sha256` shown next to that file in its
[release](https://github.com/juanigarciadev/talis/releases) (upper or lower case does not matter). If it differs,
do not run it.

Every release also carries a `.minisig` signature next to the installer, made with a key that only the maintainer
holds (its public half is in [`shared/src/update.rs`](shared/src/update.rs)). The programs check it before
installing an update; to check one by hand, use [minisign](https://jedisct1.github.io/minisign/):

```powershell
minisign -Vm .\TalisFiles-Setup.exe -P RWRNVVm7bs+edPvyS0nENPz8ELTvNERWS7312Wh2HD04uNSdKbih90o3
```

How to report a problem, and what the programs change in your system, is in the [security policy](SECURITY.md).

</details>

## Linux

Every program runs on Linux, tried on **KDE Plasma with Wayland**, and is meant to have the same features as on Windows,
adapted to each system. Each release has its
[portable and Linux downloads](#portable-and-linux-downloads). Files, Shot, Notes and Replay install themselves for your user with `--setup` (`talis-files --setup`).

- **Files:** the launcher with the Super key, the icon next to the clock, network locations (shared folders, SFTP and
  WebDAV through KDE), and video and sound preview (needs `ffmpeg`).
- **Shot:** the same marks as on Windows, with Print Screen taken from whichever program has it and given back when
  you turn it off. The selection can cross several monitors.
- **Replay:** the recorder, its global shortcuts, the library and the editor, with PC, Discord and microphone apart.
  It needs a graphics card that encodes H.264 or AV1 through VA-API.
- What is still missing, above all the **global shortcuts and the launcher on desktops other than Plasma**, is listed in
  [Talis Shot](apps/shot/README.md#linux) and [Talis Files](apps/files/README.md#linux).

## Roadmap

Ideas for later, in no particular order. What belongs to one program is in its own README.

<details>
<summary><b>The ideas</b></summary>


- [ ] **A clipboard history:** text, pictures and files copied before, with search and pinned items, that never keeps
  what a password manager marks as private.
- [ ] **Linux and macOS.** The programs run on Linux (see [above](#linux); tried only on KDE Plasma with
  Wayland). What is still missing, above all **global shortcuts and the launcher on desktops other
  than Plasma** (GNOME, X11 sessions, tiling compositors), is listed in [Talis Shot](apps/shot/README.md#linux).
  macOS has not been started. Until now the programs were Windows only. The interface already comes from
  [GPUI](https://crates.io/crates/gpui), which also runs on both, so the work is the code that talks to Windows.
  The first step, for the two programs, is the same: **put everything that touches the system behind one layer per
  operating system** (`#[cfg(windows)]` / `#[cfg(unix)]` / `#[cfg(target_os = "macos")]`), with the same functions
  and a Windows implementation that stays as it is. That layer holds:
  - Capturing the screen (Talis Shot): X11 is direct; Wayland and macOS ask the system for permission through a
    portal or a prompt.
  - Global shortcuts, the tray icon, the launcher and the window frame.
  - Installing and updating: an installer and updater for each system instead of the `.exe`.
  - In Talis Files: the Windows context menu (`shellmenu.rs`), being the default explorer and the "Open in" entry
    (`system.rs`), drive letters, `.lnk` shortcuts, file attributes, network drives and the whole-computer search,
    which reads the NTFS index.

  With that layer, a system is a new implementation of it, not a rewrite. Talis Shot is the smaller one and goes
  first; for Talis Files the first goal would be to browse, preview and operate on files, leaving out replacing
  the system's explorer.

</details>

## Building from source

<details>
<summary><b>How to build it</b></summary>

Developed on Windows 10 with Rust 1.100 (`x86_64-pc-windows-gnu` toolchain), and on Linux (Fedora, KDE Plasma) with
the usual `x86_64-unknown-linux-gnu` one. No Visual Studio or Windows SDK needed. The steps below are for Windows; on
Linux, `cargo build --release` is enough once the system libraries are installed
([which ones](CONTRIBUTING.md#on-linux)).

1. Install Rust with [rustup](https://rustup.rs) and the GNU toolchain.
2. Unpack [w64devkit](https://github.com/skeeto/w64devkit) into `%USERPROFILE%\w64devkit` and add its `bin` to
   the `PATH` (it provides `gcc`, `dlltool`, `windres` and `ar`).
3. `cargo build --release` builds every program into `target\release\`. For just one:
   `cargo build --release -p talis-files`.
4. `cargo test --release` runs all the tests.

Some programs need something else; see their README.

</details>

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Every program is meant to have the same features on Windows and on Linux: a
change for only one of them is welcome, but has to say so.

## Repository

```
apps/      one folder per program, each with its own README, version and installer
shared/    what they all use: installer window, updater, language, colors and fonts
build/     what GPUI needs to build with this toolchain
```

The look (colors, type, sizes, motion) is described in [DESIGN.md](DESIGN.md).

### What is in `build/`

GPUI does not build as is with the GNU toolchain; this folder solves it:

- `shaders/`: GPUI's HLSL shaders, precompiled. Normally `fxc.exe` from the Windows SDK compiles them.
  `shaders.py` generates them with `d3dcompiler_47.dll`, which Windows ships. Run it again if the GPUI version
  changes (the command is at the top of the script).
- `lib/libgcc_eh.a`: an empty library (`ar rcs libgcc_eh.a`). The linker asks for it and w64devkit does not
  include it.

### Releasing

Each program has its own versions, one for both systems. How to publish one is in
[CONTRIBUTING.md](CONTRIBUTING.md#releasing-maintainer). With a
[VirusTotal API key](https://www.virustotal.com/gui/my-apikey) in `VT_API_KEY`, `publish.sh` also uploads the
installer there and links the scan in the release notes.

## The name

I really like stars. The first time I read "Tauri", while looking for projects made in Rust, I assumed it came
from *Alpha Centauri*, and I loved the idea: pick a star and keep just a piece of its name.

Full disclosure: I have no idea whether Tauri knows it is named after a star. It is entirely possible that I
made the whole thing up and they are finding out right now. I liked the idea too much to check.

So this suite is **Talis**, from **Talitha**, a star in the Big Dipper's constellation, Ursa Major. Its name
comes from the Arabic for "the third".

## License

[MIT](LICENSE).

### Third-party licenses

- [Inter](https://rsms.me/inter/): SIL Open Font License, in `shared/assets/fonts/LICENSE-Inter.txt`.
- [Lucide](https://lucide.dev): ISC license.
- GPUI (whose compiled shaders are in `build/shaders`) and
  [gpui-component](https://github.com/longbridge/gpui-kit): Apache-2.0.
- WinRAR is a separate program with its own license.
