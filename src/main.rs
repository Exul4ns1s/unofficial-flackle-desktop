//! Flackle for Linux.
//!
//! Like the official Windows client (a Tauri 2 shell), this opens https://flackle.com in a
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
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_opener::OpenerExt as _;

const START_URL: &str = "https://flackle.com/app";
const TRAY_ID: &str = "flackle-tray";
/// Honest engine (WebKitGTK) so Cloudflare Turnstile doesn't flag a UA mismatch;
/// the `FlackleDesktop/1.0` token is what the site uses to recognise the desktop client.
const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) \
                          Version/18.0 Safari/605.1.15 FlackleDesktop/1.0";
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
    if let Ok(enabled) = app.autolaunch().is_enabled() {
        s.open_on_startup = enabled;
    }
    s
}

#[tauri::command]
fn set_open_on_startup(app: AppHandle, store: State<'_, settings::SettingsStore>, enabled: bool) -> Result<(), String> {
    let al = app.autolaunch();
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

/// WebKitGTK derives its device scale from GtkSettings:gtk-xft-dpi. Without an
/// xsettings/GNOME daemon (e.g. plain Hyprland) that is -1, giving a devicePixelRatio of
/// -1/96 and a huge negative viewport, so the page renders off-screen.
#[cfg(target_os = "linux")]
fn fix_gtk_dpi() {
    use gtk::prelude::*;
    if let Some(s) = gtk::Settings::default() {
        let dpi: i32 = s.property("gtk-xft-dpi");
        if dpi <= 0 {
            eprintln!("[gtk] gtk-xft-dpi was {dpi}; forcing 96 DPI");
            s.set_property("gtk-xft-dpi", 96 * 1024);
        }
    }
}

/// Memory tuning is on unless FLACKLE_NO_TRIM is set (for comparing).
fn memory_trim() -> bool {
    std::env::var_os("FLACKLE_NO_TRIM").is_none()
}

/// Ask WebKit's web process to free caches and garbage-collect sooner. Must run before the
/// first webview is created. Thresholds are fractions of the limit; no kill threshold, so
/// the page is never killed, only trimmed.
#[cfg(target_os = "linux")]
fn set_memory_pressure() {
    if !memory_trim() {
        return;
    }
    let limit_mb: u32 = std::env::var("FLACKLE_MEMORY_LIMIT_MB")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(400);
    let mut s = webkit2gtk::MemoryPressureSettings::new();
    s.set_memory_limit(limit_mb);
    s.set_conservative_threshold(0.5);
    s.set_strict_threshold(0.75);
    webkit2gtk::WebsiteDataManager::set_memory_pressure_settings(&mut s);
}

#[cfg(target_os = "linux")]
fn tune_webkit(window: &tauri::WebviewWindow) {
    let _ = window.with_webview(|pv| {
        use webkit2gtk::glib::prelude::*;
        use webkit2gtk::{PermissionRequestExt, SettingsExt, WebViewExt};
        let wv = pv.inner();
        if let Some(s) = WebViewExt::settings(&wv) {
            // Voice/video calls and screen share.
            s.set_enable_webrtc(true);
            s.set_enable_media_stream(true);
            s.set_enable_mediasource(true);
            s.set_media_playback_requires_user_gesture(false);
            s.set_javascript_can_access_clipboard(true);
            let dev = std::env::var_os("FLACKLE_DEVTOOLS").is_some();
            s.set_enable_developer_extras(dev);
            s.set_enable_write_console_messages_to_stdout(dev);
            if memory_trim() {
                // Back/forward page cache: keeps previous pages alive in memory.
                s.set_enable_page_cache(false);
            }
        }
        if memory_trim() {
            // Smallest in-memory caches; the default ("web browser") is tuned for tabbed browsing.
            use webkit2gtk::WebContextExt;
            if let Some(ctx) = wv.context() {
                ctx.set_cache_model(webkit2gtk::CacheModel::DocumentViewer);
            }
        }
        // WebKitGTK denies these by default; the Windows client (WebView2) allows them.
        wv.connect_permission_request(|_, req| {
            let ok = req.is::<webkit2gtk::UserMediaPermissionRequest>()
                || req.is::<webkit2gtk::DeviceInfoPermissionRequest>()
                || req.is::<webkit2gtk::NotificationPermissionRequest>();
            if ok {
                req.allow();
            }
            ok
        });
    });
}

fn main() {
    let start_hidden = std::env::args().any(|a| a == "--minimized");

    tauri::Builder::default()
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

            #[cfg(target_os = "linux")]
            {
                fix_gtk_dpi();
                set_memory_pressure();
            }

            let nav_handle = handle.clone();
            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(std::env::var("FLACKLE_URL").unwrap_or_else(|_| START_URL.into()).parse()?))
                .title("Flackle")
                .inner_size(1280.0, 800.0)
                .min_inner_size(940.0, 560.0)
                .decorations(false)
                .visible(!start_hidden)
                .user_agent(USER_AGENT)
                .initialization_script(CONTROLS_JS)
                .initialization_script(if std::env::var_os("FLACKLE_DEVTOOLS").is_some() { include_str!("debug_probe.js") } else { "" })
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
            #[cfg(target_os = "linux")]
            tune_webkit(&window);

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
