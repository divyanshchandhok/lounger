<p align="center">
  <img src="assets/icon.svg" width="88" height="88" alt="Lounger logo">
</p>

<h1 align="center">Lounger</h1>

<p align="center">
  Drive your desktop from the couch. Lounger turns a game controller into a mouse and keyboard<br>
  on Windows, macOS and Linux (Wayland and X11).
</p>

<p align="center">
  <a href="https://github.com/divyanshchandhok/lounger/actions/workflows/ci.yml"><img src="https://github.com/divyanshchandhok/lounger/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/rust-2024-orange?logo=rust" alt="Rust 2024">
  <img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue" alt="License">
</p>

<p align="center">
  <img src="docs/screenshots/dashboard.png" width="820" alt="Lounger dashboard with a live controller view">
</p>

Xbox, PlayStation, Switch Pro and most generic controllers work. Lounger is an open-source take on the
ideas behind *Controller Companion*: it reads Controller Companion `.cfg` profiles as-is, but shares no
code with that program.

## Features

- **Mouse and scrolling**: the left stick moves the cursor with acceleration and sub-pixel precision. The
  right stick scrolls, using high-resolution wheel events where the OS supports them. Back + LT slows the
  cursor down for precise work.
- **Layers**: hold Back (or a button bound to Alt 1–7) to give every button a second meaning.
- **Spiral on-screen keyboard**: click the left stick, circle the stick to pick a letter, then press A to
  type it. The keyboard is drawn in its own transparent window, which stays on top and never takes focus.
- **Per-app profiles** switch automatically when the focused app changes.
- **Steps aside for games**: Lounger pauses itself while a fullscreen app has focus. Back + Start pauses
  or resumes it by hand, and pressing it in a fullscreen app adds that app to an allow-list.
- **Bindings editor** with a live controller view: click a button to remap it. Commands are checked as you
  type.

| Bindings editor | App profiles |
|---|---|
| ![Bindings editor](docs/screenshots/bindings.png) | ![App profiles](docs/screenshots/profiles-list.png) |

## Install

Download a build for your platform from [Releases](https://github.com/divyanshchandhok/lounger/releases),
or build from source with a recent stable Rust toolchain:

```sh
cargo build --release
./target/release/lounger
```

On Linux, building needs the `libudev` development headers (`libudev-dev` on Debian/Ubuntu,
`systemd-devel` on Fedora).

## Default controls

| Input | Action |
|---|---|
| Left stick | Move the mouse |
| Right stick | Scroll |
| A / X / RS click | Left / right / middle click |
| B | Backspace |
| Y | Play / pause |
| D-pad | Arrow keys |
| LB / RB | Previous / next track |
| LT / RT | Ctrl / Shift |
| Start | Enter |
| Guide | Start menu (Super) |
| LS click | On-screen keyboard |
| Back + Start | Pause / resume |
| Back + RS click | Help overlay |
| Back + B | Escape |
| Back + X | Show desktop |
| Back + RB | Switch windows |
| Back + D-pad up / down | Volume |
| Back + LT | Precision cursor |

Every binding can be changed in the app. The bindings editor lists the rest.

## Platform notes

### Linux

Lounger sends input through `/dev/uinput`, the kernel's virtual input device, so it works the same way on
every Wayland compositor and on X11. Your user needs write access to `/dev/uinput`:

```sh
sudo modprobe uinput
sudo cp packaging/60-lounger.rules /etc/udev/rules.d/
sudo udevadm control --reload && sudo udevadm trigger
```

Then log out and back in. Steam's `steam-devices` package installs an equivalent rule.

Per-app profiles and pausing in fullscreen apps need to know which window has focus. Lounger gets this
from:

| Desktop | Source |
|---|---|
| Hyprland | Built in, through its IPC socket |
| Sway | Built in, through `swaymsg` |
| KDE Plasma | Needs [`kdotool`](https://github.com/jinliu/kdotool). It does not report fullscreen, so pausing in fullscreen apps is off |
| X11 | Needs `xprop` |
| GNOME (Wayland) | Not supported yet. The mouse and keyboard still work, but app profiles don't |

The overlay window uses the app id `lounger-overlay`. On Hyprland and Sway, Lounger adds window rules
itself so the overlay floats and never takes focus. On other compositors, add an equivalent rule if the
overlay steals focus.

### macOS

Grant Lounger **Accessibility** permission (System Settings → Privacy & Security → Accessibility) so it
can move the mouse and type.

### Windows

No setup is needed. Input goes through `SendInput`.

## Configuration

Settings and profiles are plain-text files in your config directory:

| OS | Location |
|---|---|
| Linux | `~/.config/lounger` |
| macOS | `~/Library/Application Support/dev.lounger.lounger` |
| Windows | `%APPDATA%\lounger\lounger\config` |

Set `LOUNGER_CONFIG_DIR` to use a different directory.

```text
settings.toml            mouse speed, dead zones, key repeat, pause rules, appearance
profiles/desktop.cfg     bindings used everywhere
profiles/keyboard.cfg    bindings while the on-screen keyboard is open
profiles/apps/*.cfg      per-app profiles
```

Profiles have one binding per line, in the form `[layers] <input> [@ label]: <command>`:

```text
title: Kodi
process: kodi kodi.bin
a: mouse left
back b @ Escape: key Escape norepeat
right stick: mouse scroll
left trigger: mouse scaler 0.25
y: cmd keyCombo LControlKey C
```

The command reference in the bindings editor lists every command and key name.

## How it works

```text
 gilrs ──► InputReader ──► Engine thread (~120 Hz) ──► Output backend
           dead zones,      picks the profile for     uinput (Linux)
           pad merging      the focused window,       SendInput (Windows)
                            runs the bindings         CGEvent (macOS)
                                  │
          window watcher ─────────┤  focused app, fullscreen state
                                  ├──► Snapshot ──► egui UI
                                  └──► JSON frames ──► overlay process
```

- **`engine`**: the real-time loop. It chooses a mode (paused, keyboard, app profile or desktop), runs the
  compiled bindings, and publishes a snapshot for the UI. When it switches profiles, buttons that are still
  held don't fire.
- **`bindings`**: compiles profile commands into small state machines (key hold, auto-repeat, chords,
  analog mouse movement, digital sticks, trigger thresholds). Higher layers shadow lower ones for each
  button.
- **`profile`**: a parser and writer for the `.cfg` format that round-trips Controller Companion files.
- **`window`**: per-platform detection of the focused window (Win32, NSWorkspace, Hyprland, Sway, KWin, X11).
- **`overlay`**: the on-screen keyboard runs as a child process (`lounger --overlay`) that reads frames
  from its stdin. This lets it animate while the main window is minimized, and lets tiling compositors
  match it with window rules.
- **`ui`**: an [egui](https://github.com/emilk/egui) app with a custom theme and a vector-drawn controller.

## Development

```sh
cargo test                                   # unit tests: parser, bindings, keyboard, settings
cargo clippy --all-targets -- -D warnings
cargo test ui_preview -- --ignored           # render every page to target/ui-preview/*.png
```

The UI preview test renders each page offscreen with `egui_kittest`. This is how the screenshots above are
made.

## License

Licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. The bundled
Inter font is under the [SIL Open Font License](assets/fonts/Inter-LICENSE.txt).
