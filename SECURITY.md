# Security

## Reporting a problem

Please do not open a public issue for a security problem. Report it privately: **Security** tab of this
repository, then **Report a vulnerability**. Include the program and its version, your Windows version and the
steps to reproduce it.

Only the latest release of each program gets fixes.

## Official downloads

Talis is published only in this repository's [releases](https://github.com/juanigarciadev/talis/releases). An
installer offered anywhere else is not from this project. [Check the SHA-256](README.md#checking-your-installer)
of what you downloaded.

The installers are not code-signed yet.

## What the programs do that matters for security

Shot and Files:

- No accounts and no telemetry.
- Install for the current user in `%LOCALAPPDATA%\Programs`, without administrator rights.
- Ask GitHub for new versions when the installed copy starts. A download is only run if its signature is valid:
  every release file is signed with a key that only the maintainer holds (minisign, Ed25519; the public half is in
  `shared/src/update.rs`), and the SHA-256 that GitHub publishes is checked too. A compromised GitHub account or a
  swapped file cannot make the programs install something that was not signed. The signature names the file and
  the version too, so an old release cannot be offered as a newer one. If the key itself were stolen,
  that protection is gone: that is the risk that is left.
- If an update cannot be installed or the new version closes as soon as it opens, the previous version comes
  back by itself, and `setup-failed.log` in the program's folder says what happened (no file names).
- **Transfer by QR** starts a web server on your local network, only while its dialog is open. The address holds a
  random code, but it is plain HTTP: use it on networks you trust.

Talis (the portable hub):

- Is not installed. When you open it, it replaces its own file with the newest version, if there is one.
- Downloads the installers you ask for, checks their SHA-256 and signature and runs them.

Talis Files:

- The clipboard history, on unless you turn it off, keeps a process running that notes what you copy and saves it,
  unencrypted, in the program's settings folder (on Linux readable only by you). What password managers mark as secret
  is left out; anything else, passwords copied by hand included, is kept until you delete it. Uninstalling deletes it.
  On Windows it installs a low-level keyboard hook to catch its shortcut.
  Choosing an item presses the paste keys for you (on Plasma, through `org_kde_kwin_fake_input`).
- Writes only to your part of the registry (`HKCU`): the "Open in Talis Files" entries, being the default for
  folders and `Win+E`, starting the launcher with Windows and the *Installed apps* entry.
- With the Windows key option on (off by default), installs a low-level keyboard hook to catch that key.
- Updates only when you press **Update**.
- Opens programs as administrator only when you ask, and Windows asks you to confirm.
- Under **More options**, loads the menu extensions other programs have added to Windows.
- Under **Convert to**, runs your installed `ffmpeg` or LibreOffice on the files you picked.
- In a Git repository, runs your installed `git` to show the state of files, with the programs that the
  repository's own configuration could make it run turned off.

Talis Shot:

- Installs new versions by itself when it starts.
- Captures stay on your computer unless you share them.

Talis Replay:

- Records the screen and the sound while it runs, and keeps only the last seconds, in memory. It writes to disk when you
  save a clip or start a recording. Nothing is uploaded.
- Starts with the session only if you choose it.
- On Linux it asks once, through the desktop, which screen to record and remembers that permission; to keep sounds apart
  it adds virtual audio outputs and links programs to them, which go away when it closes.

The icon in the tray (Shot, Notes, Files and Replay; off unless chosen):

- For Notes, and Shot on Linux, a small copy of the program stays running to hold it and starts with the session
  (`HKCU\...\Run`, or `~/.config/autostart`). Turning it off or uninstalling removes both.
