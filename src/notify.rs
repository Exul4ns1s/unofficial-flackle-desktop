//! Desktop notifications (freedesktop D-Bus via notify-rust) and the avatar icon cache.

use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

const MAX_ICON_BYTES: usize = 2 * 1024 * 1024;
const FALLBACK_ICON: &[u8] = include_bytes!("../icons/badges/icon-0.png");

fn cache_dir(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_cache_dir().ok().map(|d| d.join("notification-icons"))
}

fn host_allowed(u: &url::Url) -> bool {
    u.scheme() == "https"
        && u.host_str().map_or(false, |h| h == "flackle.com" || h.ends_with(".flackle.com"))
}

fn fallback_path(app: &AppHandle) -> Option<String> {
    let dir = cache_dir(app)?;
    std::fs::create_dir_all(&dir).ok()?;
    let p = dir.join("fallback.png");
    if !p.exists() {
        std::fs::write(&p, FALLBACK_ICON).ok()?;
    }
    Some(p.to_string_lossy().into_owned())
}

/// Download (and cache) an avatar for a notification. Returns a local file path.
/// `fallback` is "dm" or "group" in the web app; both use the app icon here.
pub async fn prepare_icon(app: &AppHandle, url: Option<String>, _fallback: &str) -> Option<String> {
    let Some(raw) = url.filter(|u| !u.is_empty()) else {
        return fallback_path(app);
    };
    let Ok(parsed) = url::Url::parse(&raw) else { return fallback_path(app) };
    if !host_allowed(&parsed) {
        return fallback_path(app);
    }
    let dir = cache_dir(app)?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    raw.hash(&mut h);
    let path = dir.join(format!("{:016x}.img", h.finish()));
    if path.exists() {
        return Some(path.to_string_lossy().into_owned());
    }
    let fetched = async {
        let resp = reqwest::get(parsed).await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        if resp.content_length().map_or(false, |l| l as usize > MAX_ICON_BYTES) {
            return None;
        }
        let bytes = resp.bytes().await.ok()?;
        (bytes.len() <= MAX_ICON_BYTES).then_some(bytes)
    }
    .await;
    match fetched {
        Some(bytes) => {
            let _ = std::fs::create_dir_all(&dir);
            if std::fs::write(&path, &bytes).is_ok() {
                Some(path.to_string_lossy().into_owned())
            } else {
                fallback_path(app)
            }
        }
        None => fallback_path(app),
    }
}

pub fn send(app: &AppHandle, title: String, body: String, icon_path: Option<String>) -> Result<(), String> {
    let mut n = notify_rust::Notification::new();
    n.appname("Flackle").summary(&title).body(&body).action("default", "Open");
    if let Some(p) = icon_path.as_deref() {
        n.icon(p);
    }
    let handle = n.show().map_err(|e| e.to_string())?;
    let app = app.clone();
    // Clicking the notification brings the window back, like on Windows.
    std::thread::spawn(move || {
        handle.wait_for_action(|action| {
            if action == "default" {
                crate::show_main(&app);
            }
        });
    });
    Ok(())
}
