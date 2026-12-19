# unofficial-flackle-desktop

This is unofficial and made completely by Claude.

A desktop client for [Flackle](https://flackle.com) **made specifically for Linux**, written in
Rust with [Tauri 2](https://tauri.app). It doesn't support Windows or macOS; on those, use the
official Flackle app. It isn't affiliated with or endorsed by Flackle or Folkward LLC.

> **To the Flackle developers:** if you'd like this project changed or taken down, just reach
> out and I'll happily do it, no questions asked. You can contact me at **@exulansis** on
> Flackle or **1_2.2_1** on Discord.

> **Tested on:** NixOS with Hyprland (Wayland). Other desktops and distros should work but
> haven't been tested. See [Linux compatibility](#linux-compatibility) for what to expect on yours.

## How it works

The official Windows client (`Flackle_0.2.9_x64-setup.exe`) is a thin Tauri 2 app: it opens
`https://flackle.com` in a window and adds a handful of desktop-only commands that the website
calls when it detects the desktop client. This project does the same on Linux and exposes
**the same command names**, so Flackle's own web app turns on its desktop features unchanged.
There's no reverse-engineered chat API: everything you see is the real flackle.com.

| Windows client feature | Linux implementation |
|---|---|
| Global push-to-talk (keyboard or mouse button) | Reads `/dev/input` via evdev, so it works on Wayland (needs the `input` group) |
| Idle detection (auto-away) | Same evdev input tracking |
| Message / call / friend-request notifications with avatars | freedesktop notifications over D-Bus; click to open the window |
| Tray icon with unread count, Open / Quit menu | StatusNotifierItem tray using Flackle's badge icons; the window title also shows the count |
| Close to tray, open on startup | Same settings, saved in `~/.config/com.flackle.linux/desktop-settings.json`; startup uses an XDG autostart entry |
| Custom title bar (minimize / maximize / close) | Same buttons, injected into Flackle's title bar |
| External links open in your browser | Same |
| Screen-share bar hider | Not needed on Linux (does nothing) |
| Auto-updater | Not included, since the official feed only ships Windows builds |

## Linux compatibility

### By desktop

| | GNOME | KDE Plasma | Hyprland, Sway, other tiling WMs | XFCE, Cinnamon, MATE, other X11 desktops |
|---|---|---|---|---|
| App opens and loads Flackle | Should work | Should work | ✅ Tested on Hyprland | Should work |
| Tray icon and unread badge | Needs the [AppIndicator extension](https://extensions.gnome.org/extension/615/appindicator-support/) | ✅ Built in | Needs a tray bar (e.g. waybar's `tray` module) | ✅ Built in |
| Push-to-talk and idle detection | Needs the `input` group | Needs the `input` group | Needs the `input` group | Needs the `input` group |
| Open on startup | ✅ | ✅ | ❌ Add `exec-once = flackle --minimized` (Hyprland) or `exec flackle --minimized` (Sway) | ✅ |
| Window look | Custom title bar, no native border | Custom title bar, no native border | Fine (tiling WMs don't draw borders anyway) | Custom title bar, no native border |
| Notifications | ✅ | ✅ | Needs a notification daemon (mako, dunst, swaync) | ✅ |

> **GNOME users:** GNOME hides tray icons by default. Without the AppIndicator extension you
> won't see the tray icon, and with **Close to tray** on, closing the window hides Flackle with
> no way to reopen it except launching it again. Install the extension or turn off Close to tray
> in Flackle's settings.

> **Tiling WM users (Hyprland, Sway, i3, ...):** if the page shows only the footer ("© Folkward
> LLC"), your session has no xsettings daemon. The app works around this automatically by
> forcing 96 DPI. Please open an issue if you still see it.

> **Wayland vs X11:** both work. Global push-to-talk deliberately bypasses the display server
> and reads `/dev/input` directly, because Wayland doesn't let apps grab global hotkeys.

### By distro

| Distro | How to install | Notes |
|---|---|---|
| NixOS / any distro with Nix | `nix profile install github:Exul4ns1s/unofficial-flackle-desktop` | Easiest path; the flake pulls in every dependency |
| Arch / Manjaro / EndeavourOS | Build from source (below) | `sudo pacman -S rust webkit2gtk-4.1 libayatana-appindicator gst-plugins-good gst-plugins-bad` |
| Fedora | Build from source (below) | `sudo dnf install rust cargo webkit2gtk4.1-devel libayatana-appindicator-gtk3-devel openssl-devel gstreamer1-plugins-good gstreamer1-plugins-bad-free` |
| Ubuntu 22.04+ / Debian 12+ / Mint / Pop!_OS | Build from source (below) | `sudo apt install build-essential libwebkit2gtk-4.1-dev libayatana-appindicator3-dev libssl-dev gstreamer1.0-plugins-good gstreamer1.0-plugins-bad` plus Rust from [rustup.rs](https://rustup.rs) |
| Flatpak / Snap | Not packaged | Sandboxing would block `/dev/input`, so push-to-talk wouldn't work |

Older releases (Ubuntu 20.04, Debian 11) ship only WebKitGTK 4.0 and aren't supported.

> **Push-to-talk on any distro:** add yourself to the `input` group, then log out and back in.
> - NixOS: `users.users.<you>.extraGroups = [ "input" ];`
> - Everything else: `sudo usermod -aG input $USER`
>
> Being in `input` lets any program you run read keyboard and mouse input system-wide. This app
> only compares key codes against your push-to-talk binding and never logs or stores keystrokes,
> but only do this if you're comfortable with that trade-off.

## Voice and video calls (E2EE)

> **Calls don't work in the current release (v0.1.0).** You'll see *"E2EE calls are
> unavailable on this device."* For now, make calls from flackle.com in Firefox or Chromium.

Flackle's calls are end-to-end encrypted. The engine needs WebRTC (`RTCPeerConnection`) plus a
way to encrypt media before it's sent (`RTCRtpScriptTransform` or `createEncodedStreams`).
WebKitGTK, the engine Tauri uses on Linux, is built without WebRTC on nixpkgs and most distros.

Two fixes are being tried:

| | Approach | Status |
|---|---|---|
| **A** | **Chromium engine** (Tauri 3 alpha + [`tauri-runtime-cef`](https://crates.io/crates/tauri-runtime-cef)), on the [`cef` branch](https://github.com/Exul4ns1s/unofficial-flackle-desktop/tree/cef) | Builds and runs. All E2EE APIs are present and flackle.com reaches the desktop commands. **A real call hasn't been tested yet.** Bigger download (~150–200 MB), alpha software |
| **B** | **WebKitGTK compiled with WebRTC** (GStreamer backend), the `webrtc` package in `flake.nix` | Compiling (WebKit from source takes hours). Untested; WebKitGTK's WebRTC is still experimental |

**Try A (Nix):**

```sh
git clone -b cef https://github.com/Exul4ns1s/unofficial-flackle-desktop flackle-cef
cd flackle-cef
nix develop .#cef -c cargo build --release
nix develop .#cef -c ./target/release/flackle
```

Chromium keeps its own profile, so you'll need to log in again. Screen sharing shows Chromium's
picker so you choose what to share.

**Try B (Nix, compiles WebKit, takes hours):** `nix develop .#webrtc -c cargo run --release`

## Known limitations

- **No calls in the release build:** see [Voice and video calls](#voice-and-video-calls-e2ee).
- The logged-in part of flackle.com isn't publicly downloadable, so the argument names for the
  push-to-talk, unread-badge and idle commands were inferred from the Windows binary. The
  commands accept several likely variants.
- On compositors without an xsettings daemon (e.g. plain Hyprland), GTK reports
  `gtk-xft-dpi = -1`, which makes WebKitGTK render the page off-screen. The app detects this
  and forces 96 DPI.
- XDG autostart entries are only honored if your session runs them (Hyprland doesn't by
  default; use `exec-once = flackle --minimized` instead).

## Build and run (Nix)

```sh
nix develop -c cargo build --release
nix develop -c ./target/release/flackle
```

Install it so it appears in your app launcher:

```sh
nix profile install .
```

## Build from source (non-Nix distros)

Install your distro's packages from [By distro](#by-distro), then:

```sh
git clone https://github.com/Exul4ns1s/unofficial-flackle-desktop
cd unofficial-flackle-desktop
cargo build --release
./target/release/flackle
```

To add it to your app menu:

```sh
install -Dm755 target/release/flackle ~/.local/bin/flackle
install -Dm644 icons/badges/icon-0.png ~/.local/share/icons/hicolor/64x64/apps/flackle.png
install -Dm644 flackle.desktop ~/.local/share/applications/flackle.desktop
```

(`~/.local/bin` must be on your `PATH`.)

## Debugging

- `FLACKLE_DEVTOOLS=1` enables the WebKit inspector, prints page console output to the terminal
  and injects a probe that logs layout and API state.
- `FLACKLE_URL=<url>` loads a different start page.

## Updating for a new Flackle release

1. Extract the new Windows installer: `7z x Flackle_<version>_x64-setup.exe`.
2. Run `strings` on `flackle-desktop.exe` and compare the custom command names
   (`register_ptt_shortcut`, `set_unread_badge`, ...) with `build.rs`.
3. Add or adjust commands in `src/main.rs` and permissions in `capabilities/default.json`.

## Assets

The tray icons in `icons/badges/` are Flackle's own, served publicly at
`https://flackle.com/icons/badges/full/`. They belong to Folkward LLC.
