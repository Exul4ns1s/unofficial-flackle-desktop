// Same custom command set as the official Windows client (flackle-desktop 0.2.9).
// Listing them in an app manifest generates `allow-<command>` permissions, which the
// capability file grants to the remote https://flackle.com origin.
const COMMANDS: &[&str] = &[
    "arm_screenshare_bar_hider",
    "get_app_settings",
    "main_window_hidden",
    "prepare_notification_icon",
    "register_ptt_mouse",
    "register_ptt_shortcut",
    "request_window_close",
    "send_desktop_notification",
    "set_close_to_tray",
    "set_open_on_startup",
    "set_unread_badge",
    "system_idle_seconds",
    "unregister_ptt_mouse",
    "unregister_ptt_shortcut",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("failed to run tauri-build");
}
