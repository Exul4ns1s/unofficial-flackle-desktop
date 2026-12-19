# Choosing an edition: WebKit or Chromium

Unofficial Flackle for Linux comes in two editions. Both load the real flackle.com and give you
the same desktop features: tray icon with unread count, notifications, global push-to-talk,
idle status, close to tray and open on startup. They differ in the **web engine** that draws
the page, and that decides whether calls work and how much memory the app uses.

## Quick answer

| You want… | Pick |
|---|---|
| Voice/video calls and screen share in the app | **Chromium edition** |
| The lightest app, and you make calls in your browser (or not at all) | **WebKit edition** |

## Side by side

| | WebKit edition | Chromium edition |
|---|---|---|
| Release tag | `vX.Y.Z` | `vX.Y.Z-chromium` |
| Web engine | WebKitGTK (from your system or bundled) | Chromium (CEF, bundled) |
| Text chat, servers, DMs | ✅ | ✅ |
| Notifications, tray, unread badge | ✅ | ✅ |
| Global push-to-talk, idle status | ✅ | ✅ |
| **Voice/video calls (E2EE)** | ❌ *"E2EE calls are unavailable on this device"* | ✅ |
| **Screen share** | ❌ | ✅ (on Wayland, you pick the screen in your desktop's own dialog) |
| **Memory use** (logged in, idle)¹ | **~540 MB** | ~700 MB |
| Download size | ~10 MB | ~150–200 MB |
| Tauri version | 2 (stable) | 3 (alpha) |
| Maturity | More tested | Newer; report bugs in the issues |

¹ Measured with PSS (memory each process really uses, with shared memory split fairly) across
all the app's processes, on the same logged-in Flackle page after it settled. Your numbers
will vary with servers, open channels and media.

## Why calls only work in the Chromium edition

Flackle encrypts calls end to end. Before joining one, the site checks that the engine has:

- **WebRTC** (`RTCPeerConnection`), the browser feature that carries live audio and video, and
- a way to **encrypt audio/video frames before they're sent**: either `RTCRtpScriptTransform`
  (Safari-style) or `createEncodedStreams` (Chromium-style).

WebKitGTK *can* do this, but almost every Linux distro, and the nixpkgs build, compiles it with
WebRTC switched off because it's still marked experimental upstream. Without it, Flackle
refuses to start the call. Chromium always includes WebRTC, so the Chromium edition passes
Flackle's check, just like the official Windows app (which uses Microsoft's Chromium-based
WebView2).

A WebKitGTK compiled with WebRTC may fix calls in the WebKit edition in future, but WebKit
takes hours to compile, so it can't be bundled in the regular release builds yet.

## Why the Chromium edition uses more memory

Chromium splits work across many processes (browser, page, GPU, network, audio, utilities) and
keeps more in memory for speed. The Chromium edition already turns off features this app
doesn't need: Safe Browsing, Translate, the spare page process, the back/forward page cache and
Cast discovery. That saves only ~30 MB. Most of the remaining difference is how Chromium
itself is built.

The WebKit edition runs three processes and uses WebKit's smallest cache settings.

## Desktop notes for both editions

- **Push-to-talk** needs access to input devices: `sudo usermod -aG input $USER`, then log out
  and back in (NixOS: add `"input"` to `users.users.<you>.extraGroups`). This lets programs you
  run read keyboard and mouse input system-wide. The app only compares key codes against your
  push-to-talk binding and never logs keystrokes.
- **GNOME** hides tray icons unless you install the AppIndicator extension.
- **Hyprland/Sway**: add `exec-once = flackle --minimized` (or `exec`) to start with your session.
- The two editions keep **separate logins** (different engines, different profiles), so you'll
  sign in again if you switch.

## Switching editions

Download the other edition's AppImage from the [releases page](https://github.com/Exul4ns1s/unofficial-flackle-desktop/releases)
and run it. Close the other one first: only one copy of the app runs at a time.
