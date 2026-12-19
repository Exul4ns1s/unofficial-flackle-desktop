//! Flackle for Linux.
//!
//! Chromium (CEF) build. Like the official Windows client (a Tauri shell over WebView2),
//! this opens https://flackle.com in a
//! native window and exposes the same desktop commands under the same names, so the
//! website's own desktop integration (push-to-talk, notifications, tray, unread badge,
//! idle status, startup / close-to-tray settings) works unchanged.

mod input;
mod notify;
mod settings;

use serde_json::Value;
use std::sync::Arc;
use tauri::image::Image;
use tauri::ipc::{InvokeBody, Request};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::webview::{PermissionKind, PermissionResponse};
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_opener::OpenerExt as _;

const START_URL: &str = "https://flackle.com/app";
const TRAY_ID: &str = "flackle-tray";
/// Honest engine (Chromium via CEF) so Cloudflare Turnstile doesn't flag a UA mismatch;
/// the `FlackleDesktop/1.0` token is what the site uses to recognise the desktop client.
const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) \
                          Chrome/156.0.0.0 Safari/537.36 FlackleDesktop/1.0";
const CONTROLS_JS: &str = include_str!("titlebar_controls.js");

const BADGES: [&[u8]; 11] = [
    include_bytes!("../icons/badges/icon-0.png"),
    include_bytes!("../icons/badges/icon-1.png"),
    include_bytes!("../icons/badges/icon-2.png"),
    include_bytes!("../icons/badges/icon-3.png"),
    include_bytes!("../icons/badges/icon-4.png"),
    include_bytes!("../icons/badges/icon-5.png"),
    include_bytes!("../icons/badges/icon-6.png"),
    include_bytes!("../icons/badges/icon-7.png"),
    include_bytes!("../icons/badges/icon-8.png"),
    include_bytes!("../icons/badges/icon-9.png"),
    include_bytes!("../icons/badges/icon-9plus.png"),
];

type Hub = Arc<input::InputHub>;

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn close_or_hide(app: &AppHandle) {
    let to_tray = app.state::<settings::SettingsStore>().get().close_to_tray;
    if to_tray {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.hide();
        }
    } else {
        app.exit(0);
    }
}

/// Read one argument from the raw invoke body, trying likely key names, then any value.
/// Used where the logged-in web bundle (which names the args) isn't publicly fetchable.
fn raw_arg(req: &Request<'_>, keys: &[&str]) -> Option<Value> {
    match req.body() {
        InvokeBody::Json(Value::Object(m)) => keys
            .iter()
            .find_map(|k| m.get(*k))
            .or_else(|| m.values().next())
            .cloned(),
        InvokeBody::Json(v) if !v.is_null() => Some(v.clone()),
        _ => None,
    }
}

// ---------------------------------------------------------------- commands

#[tauri::command]
fn get_app_settings(app: AppHandle, store: State<'_, settings::SettingsStore>) -> settings::DesktopSettings {
    let mut s = store.get();
    if let Ok(enabled) = app.autostart().is_enabled() {
        s.open_on_startup = enabled;
    }
    s
}

#[tauri::command]
fn set_open_on_startup(app: AppHandle, store: State<'_, settings::SettingsStore>, enabled: bool) -> Result<(), String> {
    let al = app.autostart();
    if enabled {
        al.enable().map_err(|e| format!("failed to enable autostart: {e}"))?;
    } else {
        al.disable().map_err(|e| format!("failed to disable autostart: {e}"))?;
    }
    store.update(|s| s.open_on_startup = enabled)
}

#[tauri::command]
fn set_close_to_tray(store: State<'_, settings::SettingsStore>, enabled: bool) -> Result<(), String> {
    store.update(|s| s.close_to_tray = enabled)
}

#[tauri::command]
fn request_window_close(app: AppHandle) {
    close_or_hide(&app);
}

#[tauri::command]
fn main_window_hidden(app: AppHandle) -> bool {
    app.get_webview_window("main").map_or(true, |w| {
        !w.is_visible().unwrap_or(false) || w.is_minimized().unwrap_or(false)
    })
}

#[tauri::command]
fn set_unread_badge(app: AppHandle, request: Request<'_>) -> Result<(), String> {
    let count = raw_arg(&request, &["count"]).and_then(|v| v.as_u64()).unwrap_or(0);
    let idx = (count as usize).min(10);
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let icon = Image::from_bytes(BADGES[idx]).map_err(|e| e.to_string())?;
        tray.set_icon(Some(icon)).map_err(|e| format!("set_unread_badge: tray icon update failed: {e}"))?;
        let tip = if count == 0 { "Flackle".to_string() } else { format!("Flackle ({count} unread)") };
        let _ = tray.set_tooltip(Some(tip));
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_title(&if count == 0 { "Flackle".into() } else { format!("({count}) Flackle") });
    }
    Ok(())
}

#[tauri::command]
fn system_idle_seconds(hub: State<'_, Hub>) -> u64 {
    hub.idle_seconds()
}

#[tauri::command]
fn register_ptt_shortcut(hub: State<'_, Hub>, request: Request<'_>) -> Result<(), String> {
    let v = raw_arg(&request, &["shortcut", "accelerator", "key", "combo"])
        .ok_or("missing PTT shortcut")?;
    let s = v.as_str().ok_or_else(|| format!("invalid PTT shortcut '{v}'"))?;
    let binding = input::parse_accelerator(s)?;
    hub.set_keyboard(Some(binding));
    if !*hub.any_device.lock().unwrap() {
        return Err("global push-to-talk needs access to /dev/input (add your user to the `input` group)".into());
    }
    Ok(())
}

#[tauri::command]
fn unregister_ptt_shortcut(hub: State<'_, Hub>) {
    hub.set_keyboard(None);
}

#[tauri::command]
fn register_ptt_mouse(hub: State<'_, Hub>, request: Request<'_>) -> Result<(), String> {
    let v = raw_arg(&request, &["button", "mouseButton", "code"]).ok_or("missing PTT mouse button")?;
    hub.set_mouse(Some(input::mouse_code(&v)?));
    Ok(())
}

#[tauri::command]
fn unregister_ptt_mouse(hub: State<'_, Hub>) {
    hub.set_mouse(None);
}

#[tauri::command]
async fn prepare_notification_icon(app: AppHandle, url: Option<String>, fallback: Option<String>) -> Option<String> {
    notify::prepare_icon(&app, url, fallback.as_deref().unwrap_or("dm")).await
}

#[tauri::command]
fn send_desktop_notification(
    app: AppHandle,
    title: String,
    body: String,
    icon_path: Option<String>,
) -> Result<(), String> {
    notify::send(&app, title, body, icon_path)
}

/// Windows-only on the official client (hides WebView2's "sharing your screen" bar).
#[tauri::command]
fn arm_screenshare_bar_hider() {}

// ---------------------------------------------------------------- setup

fn nav_allowed(url: &url::Url) -> bool {
    match url.scheme() {
        "https" => url.host_str().map_or(false, |h| {
            h == "flackle.com"
                || h.ends_with(".flackle.com")
                || h == "challenges.cloudflare.com"
                || h == "www.youtube-nocookie.com"
        }),
        "http" => false,
        _ => true, // about:, data:, blob:, tauri internals
    }
}

/// Camera and microphone (calls) and notifications are allowed, like WebView2 on Windows.
/// Screen share (`DisplayCapture`) is left to Chromium's own picker: an `Allow` there would
/// hand over the whole desktop with no picker. Everything else keeps CEF's default handling.
///
/// This runs on CEF's UI thread, so it must not call back into the webview: `webview.url()`
/// here waits on that same thread and deadlocks the app the moment a call asks for the mic.
/// Origin checks aren't needed: `on_navigation` keeps the window on flackle.com (plus the
/// Cloudflare captcha and YouTube embeds), and flackle.com's Permissions-Policy limits
/// camera and microphone to its own origin.
fn permission(_webview: tauri::Webview, kind: PermissionKind) -> PermissionResponse {
    match kind {
        PermissionKind::Camera | PermissionKind::Microphone | PermissionKind::Notifications => {
            PermissionResponse::Allow
        }
        _ => PermissionResponse::Default,
    }
}

#[tauri_runtime_cef::cef_entry_point]
fn main() {
    let start_hidden = std::env::args().any(|a| a == "--minimized");
    let devtools = std::env::var_os("FLACKLE_DEVTOOLS").is_some();
    let cef = tauri_runtime_cef::Cef::default().devtools(if devtools {
        tauri_runtime_cef::DevToolsPolicy::Allowed
    } else {
        tauri_runtime_cef::DevToolsPolicy::Disallowed
    });
    // Screen share on Wayland: Chromium shows its own picker and then the xdg-desktop-portal
    // dialog, which is where the screen/window is really chosen. Skip Chromium's picker there.
    // Not on X11: without a portal, this switch would share the whole screen with no prompt.
    // FLACKLE_CHROMIUM_PICKER=1 keeps Chromium's picker.
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE").map_or(false, |t| t == "wayland");
    let cef = if wayland && std::env::var_os("FLACKLE_CHROMIUM_PICKER").is_none() {
        cef.command_line_arg("use-fake-ui-for-media-stream", None::<String>)
    } else {
        cef
    };
    // Memory: the app only ever shows flackle.com, so drop Chromium features that cost RAM
    // without helping here. FLACKLE_NO_TRIM=1 turns this off for comparison;
    // FLACKLE_LOW_END=1 additionally tries Chromium's low-end device mode.
    let cef = if std::env::var_os("FLACKLE_NO_TRIM").is_none() {
        cef.safe_browsing(false)
            .disable_features([
                "SpareRendererForSitePerProcess", // an idle renderer kept warm for new pages
                "BackForwardCache",               // previous pages kept alive in memory
                "Translate",
                "OptimizationHints",
                "MediaRouter",                    // Cast discovery
                "AutofillServerCommunication",
            ])
    } else {
        cef
    };
    let cef = if std::env::var_os("FLACKLE_LOW_END").is_some() {
        cef.command_line_arg("enable-low-end-device-mode", None::<String>)
    } else {
        cef
    };
    // Debug: extra Chromium switches, space-separated (`--foo --bar=1`), for experiments.
    let cef = match std::env::var("FLACKLE_CHROMIUM_ARGS") {
        Ok(args) => args.split_whitespace().fold(cef, |cef, arg| {
            let arg = arg.trim_start_matches('-');
            match arg.split_once('=') {
                Some((k, v)) => cef.command_line_arg(k, Some(v)),
                None => cef.command_line_arg(arg, None::<String>),
            }
        }),
        Err(_) => cef,
    };
    // With FLACKLE_DEVTOOLS, log at INFO (includes page console messages) to a file.
    let cef = if devtools {
        let log = std::env::temp_dir().join("flackle-cef.log");
        eprintln!("[cef] logging to {}", log.display());
        cef.log_severity(cef::LogSeverity::INFO).log_file(log)
    } else {
        cef
    };
    // Debug only: Chrome DevTools Protocol on localhost. Unauthenticated, reachable by any local
    // process, so it is off unless FLACKLE_DEBUG_PORT is set.
    let cef = match std::env::var("FLACKLE_DEBUG_PORT").ok().and_then(|p| p.parse().ok()) {
        Some(port) => cef.remote_debugging(tauri_runtime_cef::RemoteDebugging::Port {
            port,
            allowed_origins: vec![],
        }),
        None => cef,
    };

    tauri::Builder::default()
        .runtime(cef)
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| show_main(app)))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .invoke_handler(tauri::generate_handler![
            arm_screenshare_bar_hider,
            get_app_settings,
            main_window_hidden,
            prepare_notification_icon,
            register_ptt_mouse,
            register_ptt_shortcut,
            request_window_close,
            send_desktop_notification,
            set_close_to_tray,
            set_open_on_startup,
            set_unread_badge,
            system_idle_seconds,
            unregister_ptt_mouse,
            unregister_ptt_shortcut,
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            app.manage(settings::SettingsStore::load(app.path().app_config_dir()?));
            app.manage::<Hub>(input::InputHub::start(handle.clone()));

            // Tray: same menu as the Windows client.
            let open = MenuItem::with_id(app, "open", "Open Flackle", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit Flackle", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quit])?;
            TrayIconBuilder::with_id(TRAY_ID)
                .icon(Image::from_bytes(BADGES[0])?)
                .tooltip("Flackle")
                .menu(&menu)
                .on_menu_event(|app, ev| match ev.id().as_ref() {
                    "open" => show_main(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;

            let nav_handle = handle.clone();
            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(std::env::var("FLACKLE_URL").unwrap_or_else(|_| START_URL.into()).parse()?))
                .title("Flackle")
                .inner_size(1280.0, 800.0)
                .min_inner_size(940.0, 560.0)
                .decorations(false)
                .visible(!start_hidden)
                .user_agent(USER_AGENT)
                .on_permission_request(permission)
                .devtools(std::env::var_os("FLACKLE_DEVTOOLS").is_some())
                // Injected after each page load with eval() rather than as a document-start
                // initialization script: on CEF, flackle.com's strict CSP keeps the latter from
                // running. Both scripts are idempotent.
                .on_page_load(move |w, payload| {
                    if devtools {
                        eprintln!("[debug] page load {:?} {}", payload.event(), payload.url());
                    }
                    if payload.event() == tauri::webview::PageLoadEvent::Finished
                        && payload.url().host_str().map_or(false, |h| h == "flackle.com" || h.ends_with(".flackle.com"))
                    {
                        let _ = w.eval(CONTROLS_JS);
                        if devtools {
                            let _ = w.eval(include_str!("debug_probe.js"));
                        }
                    }
                })
                .on_navigation(move |url| {
                    if nav_allowed(url) {
                        return true;
                    }
                    if matches!(url.scheme(), "http" | "https" | "mailto") {
                        let _ = nav_handle.opener().open_url(url.as_str(), None::<&str>);
                    }
                    false
                })
                .build()?;

            let close_handle = handle.clone();
            window.on_window_event(move |ev| {
                if let WindowEvent::CloseRequested { api, .. } = ev {
                    if close_handle.state::<settings::SettingsStore>().get().close_to_tray {
                        api.prevent_close();
                        if let Some(w) = close_handle.get_webview_window("main") {
                            let _ = w.hide();
                        }
                    } else {
                        close_handle.exit(0);
                    }
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Flackle");
}
