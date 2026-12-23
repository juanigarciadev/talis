# Contributing

Bug reports and ideas are welcome as [issues](https://github.com/juanigarciadev/talis/issues). Security problems
are the exception: report them as the [security policy](SECURITY.md) says.

## A useful issue

- **A bug:** the program and its version, your system and its version (on Linux, also the desktop and whether it is
  Wayland or X11), the steps to reproduce it, what you expected and what happened. A screenshot helps.
- **An idea:** what you are trying to do, not only the control you would add.

## Pull requests

Open an issue before writing the code, so that we agree on the change and your work is not lost.

## Windows and Linux: one program, two versions

**Every program is meant to have the same features on Windows and on Linux.** This matters more than how fast a
feature arrives. The same feature does not mean the same code or the same look everywhere: it is adapted to what each
system does. The icon next to the clock is a Win32 notification icon on Windows and a StatusNotifierItem on Linux;
starting with the session is the `Run` key on one and `~/.config/autostart` on the other.

So a change is expected to work on both. If you can only do one, because you only have that system or the other one
needs knowledge you lack, **the contribution is still welcome, but it has to say so:**

1. Start the pull request title with `[Windows only]` or `[Linux only]`.
2. Fill in the system section of the pull request: what is missing on the other one and, if you know, how it would
   be done there.
3. In `CHANGELOG.md`, start the entry with "On Windows," or "On Linux,".
4. In the program's README, add the missing half to its pending list (for Linux, **Pending, and it matters**).
5. Make sure the other system still builds. A change for one must not break the other.

A feature that only makes sense on one system (drive letters, the Plasma shortcut service) is not a missing half.
Say why in the pull request.

Say also what you actually ran. "Builds for Windows, not run there" is a useful and acceptable answer; saying nothing
is not.

### Where the code of each system goes

Shared logic and the GPUI interface are written once. What talks to the system is kept apart, with the same function
names on both sides so the rest of the program does not care:

| What | Windows | Linux |
|---|---|---|
| Talking to the system (Files) | `system.rs` | `system_linux.rs` |
| Icon next to the clock | `tray.rs`, `shared/src/tray_windows.rs` | `tray_linux.rs`, `shared/src/tray_linux.rs` |
| Installing (Shot, Notes) | `install.rs` | `install_linux.rs` |
| Talis Replay | `main.rs`, `engine.rs`, `windows_host.rs` | `linux/` |

For small differences, `#[cfg(windows)]` and `#[cfg(not(windows))]` beside each other are enough.

## Development

Rust 1.100 or later, from [rustup](https://rustup.rs).

### On Windows

See [Building from source](README.md#building-from-source).

### On Linux

On Fedora:

```sh
sudo dnf install clang alsa-lib-devel fontconfig-devel libxcb-devel libxkbcommon-devel libxkbcommon-x11-devel \
    openssl-devel vulkan-loader-devel wayland-devel
# Talis Replay: to build it, and to run it
sudo dnf install gstreamer1-devel gstreamer1-plugins-base-devel gstreamer1-plugins-bad-free pipewire-gstreamer \
    ffmpeg-free wl-clipboard
```

Other distributions need the same libraries under their own names.

### Checking the Windows version from Linux

You can build it, though not run it:

```sh
sudo dnf install mingw64-gcc mingw64-binutils mingw64-winpthreads-static
rustup target add x86_64-pc-windows-gnu
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-Cdlltool=/usr/bin/x86_64-w64-mingw32-dlltool" \
RC_x86_64_pc_windows_gnu=/usr/bin/x86_64-w64-mingw32-windres \
    cargo build --release --target x86_64-pc-windows-gnu
```

### Before sending a change

```sh
cargo build --release
cargo test --release
```

## Rules for the code

- Code, comments and commit messages are in English. A commit subject says what changes for whoever uses it, such
  as `Talis Launcher: icons for pinned and recent programs`.
- Every text on screen has its English and Spanish versions: `tr("Open", "Abrir")`, or `trf!` with values.
- The same thing is called the same everywhere, in every program and on both systems ("Icon in the tray").
- Small and fast: no new dependency for something a few lines can do, and nothing slow on the UI thread.
- The look follows [DESIGN.md](DESIGN.md): no control with a library's default appearance, a hand cursor on
  everything clickable, menu rows of one height with an icon each, and no middle dot as a separator.
- System changes stay in the current user (`HKCU`, `%LOCALAPPDATA%` and `%APPDATA%`; on Linux, under your home), are
  turned on by the user and are removed on uninstall. Update the [security policy](SECURITY.md) when a program starts
  doing something new with the system or the network.
- A change someone will notice goes in the program's `CHANGELOG.md`, under its next version and in `### Features`,
  `### Fixes`, `### Changes` or `### Security`. Update the READMEs that describe it.
- Logic that can break has a test. Tests only touch files they create.

## Releasing (maintainer)

A release has one version and one tag for both systems.

1. Set the version in `apps/<program>/Cargo.toml`, write its `## <version>` section in `CHANGELOG.md` and commit.
2. From Linux, `./publish-linux.sh files 0.4.2` builds both systems, packages them, signs what the updater
   downloads and publishes the release. `APPIMAGETOOL` must point at `appimagetool`.
3. `./publish.sh` does it from Windows, for Windows only.

Each signature names its file and its version (`talis-sign sign <version> <file>...`), and the programs reject an
update whose signature names another one. A program that asks for another of the suite (Shot uses the "Save as"
window of Files 0.4.2) is released after it.

## License

What you contribute is published under the [MIT license](LICENSE).
