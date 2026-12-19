//! Global push-to-talk (keyboard + mouse) and idle tracking via evdev.
//!
//! Wayland compositors don't give apps global hotkeys or idle time the way Windows does,
//! so we read `/dev/input/event*` directly. That needs the user to be in the `input` group.
//! Only key/button *codes* are compared against the registered PTT binding; nothing is
//! logged or stored.

use evdev::{Device, InputEventKind, Key};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

/// Event name the Windows client emits; payload is "pressed" / "released".
pub const PTT_EVENT: &str = "ptt-shortcut";

#[derive(Clone, Debug)]
pub struct KbBinding {
    key: u16,
    /// Each group must have at least one code held (e.g. LEFTCTRL | RIGHTCTRL).
    mods: Vec<Vec<u16>>,
}

#[derive(Default)]
struct State {
    held: HashSet<u16>,
    kb: Option<KbBinding>,
    mouse: Option<u16>,
    kb_active: bool,
    mouse_active: bool,
}

pub struct InputHub {
    state: Mutex<State>,
    last_activity: Mutex<Instant>,
    opened: Mutex<HashSet<PathBuf>>,
    pub any_device: Mutex<bool>,
}

impl InputHub {
    pub fn start(app: AppHandle) -> Arc<Self> {
        let hub = Arc::new(Self {
            state: Mutex::new(State::default()),
            last_activity: Mutex::new(Instant::now()),
            opened: Mutex::new(HashSet::new()),
            any_device: Mutex::new(false),
        });
        let h = hub.clone();
        std::thread::Builder::new()
            .name("evdev-scan".into())
            .spawn(move || {
                let mut warned = false;
                loop {
                    h.scan(&app);
                    if !warned && !*h.any_device.lock().unwrap() {
                        eprintln!(
                            "[input] no readable /dev/input devices: global push-to-talk and idle \
                             detection are disabled. Add your user to the `input` group."
                        );
                        warned = true;
                    }
                    std::thread::sleep(Duration::from_secs(3));
                }
            })
            .expect("spawn evdev scanner");
        hub
    }

    fn scan(self: &Arc<Self>, app: &AppHandle) {
        for (path, dev) in evdev::enumerate() {
            let interesting = dev.supported_keys().map_or(false, |k| {
                k.contains(Key::KEY_SPACE) || k.contains(Key::BTN_LEFT) || k.contains(Key::BTN_SIDE)
            });
            if !interesting {
                continue;
            }
            if !self.opened.lock().unwrap().insert(path.clone()) {
                continue;
            }
            *self.any_device.lock().unwrap() = true;
            let hub = self.clone();
            let app = app.clone();
            let _ = std::thread::Builder::new().name("evdev-read".into()).spawn(move || {
                hub.read_loop(dev, &app);
                hub.opened.lock().unwrap().remove(&path);
            });
        }
    }

    fn read_loop(&self, mut dev: Device, app: &AppHandle) {
        loop {
            let events = match dev.fetch_events() {
                Ok(e) => e.collect::<Vec<_>>(),
                Err(_) => return, // unplugged
            };
            for ev in events {
                match ev.kind() {
                    InputEventKind::Key(key) => {
                        self.touch();
                        // value: 0 = up, 1 = down, 2 = autorepeat
                        if ev.value() != 2 {
                            self.on_key(app, key.code(), ev.value() == 1);
                        }
                    }
                    InputEventKind::RelAxis(_) | InputEventKind::AbsAxis(_) => self.touch(),
                    _ => {}
                }
            }
        }
    }

    fn touch(&self) {
        *self.last_activity.lock().unwrap() = Instant::now();
    }

    fn on_key(&self, app: &AppHandle, code: u16, down: bool) {
        let mut emit: Option<&str> = None;
        {
            let mut s = self.state.lock().unwrap();
            if down {
                s.held.insert(code);
            } else {
                s.held.remove(&code);
            }

            if let Some(b) = s.kb.clone() {
                if code == b.key {
                    if down && !s.kb_active && b.mods.iter().all(|g| g.iter().any(|m| s.held.contains(m))) {
                        s.kb_active = true;
                        emit = Some("pressed");
                    } else if !down && s.kb_active {
                        s.kb_active = false;
                        emit = Some("released");
                    }
                }
            }
            if s.mouse == Some(code) {
                if down && !s.mouse_active {
                    s.mouse_active = true;
                    emit = Some("pressed");
                } else if !down && s.mouse_active {
                    s.mouse_active = false;
                    emit = Some("released");
                }
            }
        }
        if let Some(p) = emit {
            let _ = app.emit(PTT_EVENT, p);
        }
    }

    pub fn idle_seconds(&self) -> u64 {
        if !*self.any_device.lock().unwrap() {
            return 0;
        }
        self.last_activity.lock().unwrap().elapsed().as_secs()
    }

    pub fn set_keyboard(&self, b: Option<KbBinding>) {
        let mut s = self.state.lock().unwrap();
        s.kb = b;
        s.kb_active = false;
    }

    pub fn set_mouse(&self, code: Option<u16>) {
        let mut s = self.state.lock().unwrap();
        s.mouse = code;
        s.mouse_active = false;
    }
}

/// Parse a global-shortcut style accelerator ("Control+Shift+KeyV", "F13", "Alt+`").
pub fn parse_accelerator(s: &str) -> Result<KbBinding, String> {
    let err = || format!("invalid PTT shortcut '{s}'");
    let mut parts: Vec<&str> = s.split('+').map(str::trim).collect();
    // "Ctrl++" means Ctrl + Plus
    if s.ends_with("++") {
        parts.retain(|p| !p.is_empty());
        parts.push("+");
    }
    let key_str = parts.pop().filter(|k| !k.is_empty()).ok_or_else(err)?;
    let mut mods = Vec::new();
    for m in parts {
        let g = match m.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "commandorcontrol" | "commandorctrl" | "cmdorctrl" | "cmdorcontrol" => {
                vec![Key::KEY_LEFTCTRL.code(), Key::KEY_RIGHTCTRL.code()]
            }
            "alt" | "option" => vec![Key::KEY_LEFTALT.code()],
            "altgr" | "altgraph" => vec![Key::KEY_RIGHTALT.code()],
            "shift" => vec![Key::KEY_LEFTSHIFT.code(), Key::KEY_RIGHTSHIFT.code()],
            "super" | "meta" | "cmd" | "command" | "win" | "os" => {
                vec![Key::KEY_LEFTMETA.code(), Key::KEY_RIGHTMETA.code()]
            }
            "" => continue,
            _ => return Err(err()),
        };
        mods.push(g);
    }
    let key = key_code(key_str).ok_or_else(err)?;
    Ok(KbBinding { key, mods })
}

fn key_code(k: &str) -> Option<u16> {
    use Key as K;
    let lower = k.to_ascii_lowercase();
    // W3C KeyboardEvent.code forms
    let name = lower
        .strip_prefix("key")
        .filter(|r| r.len() == 1)
        .or_else(|| lower.strip_prefix("digit").filter(|r| r.len() == 1))
        .unwrap_or(&lower);

    let letters = [
        K::KEY_A, K::KEY_B, K::KEY_C, K::KEY_D, K::KEY_E, K::KEY_F, K::KEY_G, K::KEY_H, K::KEY_I,
        K::KEY_J, K::KEY_K, K::KEY_L, K::KEY_M, K::KEY_N, K::KEY_O, K::KEY_P, K::KEY_Q, K::KEY_R,
        K::KEY_S, K::KEY_T, K::KEY_U, K::KEY_V, K::KEY_W, K::KEY_X, K::KEY_Y, K::KEY_Z,
    ];
    let digits = [K::KEY_0, K::KEY_1, K::KEY_2, K::KEY_3, K::KEY_4, K::KEY_5, K::KEY_6, K::KEY_7, K::KEY_8, K::KEY_9];
    if name.len() == 1 {
        let c = name.as_bytes()[0];
        if c.is_ascii_lowercase() {
            return Some(letters[(c - b'a') as usize].code());
        }
        if c.is_ascii_digit() {
            return Some(digits[(c - b'0') as usize].code());
        }
    }
    let fkeys = [
        K::KEY_F1, K::KEY_F2, K::KEY_F3, K::KEY_F4, K::KEY_F5, K::KEY_F6, K::KEY_F7, K::KEY_F8,
        K::KEY_F9, K::KEY_F10, K::KEY_F11, K::KEY_F12, K::KEY_F13, K::KEY_F14, K::KEY_F15, K::KEY_F16,
        K::KEY_F17, K::KEY_F18, K::KEY_F19, K::KEY_F20, K::KEY_F21, K::KEY_F22, K::KEY_F23, K::KEY_F24,
    ];
    if let Some(n) = name.strip_prefix('f').and_then(|n| n.parse::<usize>().ok()) {
        if (1..=24).contains(&n) {
            return Some(fkeys[n - 1].code());
        }
    }
    if let Some(r) = name.strip_prefix("numpad") {
        let kp = [K::KEY_KP0, K::KEY_KP1, K::KEY_KP2, K::KEY_KP3, K::KEY_KP4, K::KEY_KP5, K::KEY_KP6, K::KEY_KP7, K::KEY_KP8, K::KEY_KP9];
        if let Ok(n) = r.parse::<usize>() {
            return kp.get(n).map(|k| k.code());
        }
        return Some(match r {
            "add" => K::KEY_KPPLUS,
            "subtract" => K::KEY_KPMINUS,
            "multiply" => K::KEY_KPASTERISK,
            "divide" => K::KEY_KPSLASH,
            "decimal" => K::KEY_KPDOT,
            "enter" => K::KEY_KPENTER,
            _ => return None,
        }
        .code());
    }
    Some(match name {
        "space" | " " => K::KEY_SPACE,
        "enter" | "return" => K::KEY_ENTER,
        "tab" => K::KEY_TAB,
        "escape" | "esc" => K::KEY_ESC,
        "backspace" => K::KEY_BACKSPACE,
        "delete" | "del" => K::KEY_DELETE,
        "insert" => K::KEY_INSERT,
        "home" => K::KEY_HOME,
        "end" => K::KEY_END,
        "pageup" => K::KEY_PAGEUP,
        "pagedown" => K::KEY_PAGEDOWN,
        "arrowup" | "up" => K::KEY_UP,
        "arrowdown" | "down" => K::KEY_DOWN,
        "arrowleft" | "left" => K::KEY_LEFT,
        "arrowright" | "right" => K::KEY_RIGHT,
        "capslock" => K::KEY_CAPSLOCK,
        "scrolllock" => K::KEY_SCROLLLOCK,
        "numlock" => K::KEY_NUMLOCK,
        "pause" => K::KEY_PAUSE,
        "printscreen" | "print" => K::KEY_SYSRQ,
        "contextmenu" => K::KEY_COMPOSE,
        "backquote" | "`" | "~" => K::KEY_GRAVE,
        "minus" | "-" => K::KEY_MINUS,
        "equal" | "=" | "plus" | "+" => K::KEY_EQUAL,
        "bracketleft" | "[" => K::KEY_LEFTBRACE,
        "bracketright" | "]" => K::KEY_RIGHTBRACE,
        "backslash" | "\\" => K::KEY_BACKSLASH,
        "semicolon" | ";" => K::KEY_SEMICOLON,
        "quote" | "'" => K::KEY_APOSTROPHE,
        "comma" | "," => K::KEY_COMMA,
        "period" | "." => K::KEY_DOT,
        "slash" | "/" => K::KEY_SLASH,
        "intlbackslash" => K::KEY_102ND,
        // modifier keys bound on their own
        "controlleft" | "ctrl" | "control" => K::KEY_LEFTCTRL,
        "controlright" => K::KEY_RIGHTCTRL,
        "shiftleft" | "shift" => K::KEY_LEFTSHIFT,
        "shiftright" => K::KEY_RIGHTSHIFT,
        "altleft" | "alt" => K::KEY_LEFTALT,
        "altright" => K::KEY_RIGHTALT,
        "metaleft" | "super" | "meta" => K::KEY_LEFTMETA,
        "metaright" => K::KEY_RIGHTMETA,
        "mediaplaypause" => K::KEY_PLAYPAUSE,
        "audiovolumemute" => K::KEY_MUTE,
        _ => return None,
    }
    .code())
}

/// Accepts a DOM `MouseEvent.button` number (0-4) or a name.
pub fn mouse_code(v: &serde_json::Value) -> Result<u16, String> {
    let err = || format!("unsupported mouse button for global PTT: {v}");
    let code = if let Some(n) = v.as_u64() {
        match n {
            0 => Key::BTN_LEFT,
            1 => Key::BTN_MIDDLE,
            2 => Key::BTN_RIGHT,
            3 => Key::BTN_SIDE,
            4 => Key::BTN_EXTRA,
            _ => return Err(err()),
        }
    } else if let Some(s) = v.as_str() {
        match s.to_ascii_lowercase().replace([' ', '_', '-'], "").as_str() {
            "left" | "mouse1" | "button0" => Key::BTN_LEFT,
            "middle" | "mouse3" | "button1" => Key::BTN_MIDDLE,
            "right" | "mouse2" | "button2" => Key::BTN_RIGHT,
            "back" | "mouse4" | "x1" | "xbutton1" | "button3" => Key::BTN_SIDE,
            "forward" | "mouse5" | "x2" | "xbutton2" | "button4" => Key::BTN_EXTRA,
            _ => return Err(err()),
        }
    } else {
        return Err(err());
    };
    Ok(code.code())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accelerators() {
        let b = parse_accelerator("Control+Shift+KeyV").unwrap();
        assert_eq!(b.key, Key::KEY_V.code());
        assert_eq!(b.mods.len(), 2);
        assert_eq!(parse_accelerator("F13").unwrap().key, Key::KEY_F13.code());
        assert_eq!(parse_accelerator("Alt+Backquote").unwrap().key, Key::KEY_GRAVE.code());
        assert_eq!(parse_accelerator("CapsLock").unwrap().key, Key::KEY_CAPSLOCK.code());
        assert_eq!(parse_accelerator("Digit5").unwrap().key, Key::KEY_5.code());
        assert!(parse_accelerator("Hyper+Q").is_err());
    }

    #[test]
    fn mouse() {
        assert_eq!(mouse_code(&serde_json::json!(3)).unwrap(), Key::BTN_SIDE.code());
        assert_eq!(mouse_code(&serde_json::json!("Forward")).unwrap(), Key::BTN_EXTRA.code());
        assert!(mouse_code(&serde_json::json!(9)).is_err());
    }
}
