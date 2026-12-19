# unofficial-flackle-desktop

This is unofficial and made completely by Claude.

A Linux desktop client for [Flackle](https://flackle.com), written in Rust with [Tauri 2](https://tauri.app).
It isn't affiliated with or endorsed by Flackle or Folkward LLC.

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

## Known limitations

- **No voice/video calls or screen share on stock NixOS.** nixpkgs builds WebKitGTK without
  WebRTC (`ENABLE_EXPERIMENTAL_FEATURES=OFF`), so `RTCPeerConnection` doesn't exist. Use
  flackle.com in Firefox or Chromium for calls, or build WebKitGTK with `-DENABLE_WEB_RTC=ON`.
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

Push-to-talk and idle detection need read access to input devices:

```nix
users.users.<you>.extraGroups = [ "input" ];
```

Other distros need Rust, `webkit2gtk-4.1`, `libsoup-3.0`, `gtk3`, `libayatana-appindicator`
and GStreamer plugins; then `cargo build --release`.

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
