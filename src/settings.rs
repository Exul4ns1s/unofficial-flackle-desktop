//! Desktop settings persisted to `<config dir>/desktop-settings.json`,
//! matching the shape returned by the Windows client's `get_app_settings`.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DesktopSettings {
    pub open_on_startup: bool,
    pub close_to_tray: bool,
}

impl Default for DesktopSettings {
    fn default() -> Self {
        Self { open_on_startup: false, close_to_tray: true }
    }
}

pub struct SettingsStore {
    path: PathBuf,
    pub inner: Mutex<DesktopSettings>,
}

impl SettingsStore {
    pub fn load(config_dir: PathBuf) -> Self {
        let path = config_dir.join("desktop-settings.json");
        let inner = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| match serde_json::from_str(&s) {
                Ok(v) => Some(v),
                Err(e) => {
                    eprintln!("failed parsing desktop settings file: {e}");
                    None
                }
            })
            .unwrap_or_default();
        Self { path, inner: Mutex::new(inner) }
    }

    pub fn get(&self) -> DesktopSettings {
        self.inner.lock().unwrap().clone()
    }

    pub fn update(&self, f: impl FnOnce(&mut DesktopSettings)) -> Result<(), String> {
        let snapshot = {
            let mut s = self.inner.lock().unwrap();
            f(&mut s);
            s.clone()
        };
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("failed to create app config dir: {e}"))?;
        }
        let json = serde_json::to_string_pretty(&snapshot)
            .map_err(|e| format!("failed serializing desktop settings file: {e}"))?;
        std::fs::write(&self.path, json).map_err(|e| format!("failed writing desktop settings file: {e}"))
    }
}
