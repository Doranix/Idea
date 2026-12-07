use std::path::PathBuf;

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::design::fonts::FontChoice;
use crate::i18n::Language;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UiConfig {
    #[serde(default, rename = "ui_font_v2")]
    pub font_choice: FontChoice,
    #[serde(default)]
    pub language: Language,
}

impl UiConfig {
    pub fn config_path() -> Option<PathBuf> {
        ProjectDirs::from("dev", "antigravity", "project-manager")
            .map(|d| d.config_dir().join("codex_ui.toml"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        std::fs::read_to_string(path)
            .ok()
            .and_then(|raw| toml::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = Self::config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(serialized) = toml::to_string_pretty(self) {
            let _ = std::fs::write(path, serialized);
        }
    }
}
