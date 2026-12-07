use std::collections::HashMap;
use std::path::PathBuf;

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Pure UI-layer layout snapshot (world coordinates of bubbles + camera transform).
/// Stored per profile inside `config_dir` — 100% isolated from domain data in `pm_core`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpaceLayout {
    #[serde(default)]
    pub camera_offset_x: f32,
    #[serde(default)]
    pub camera_offset_y: f32,
    #[serde(default = "default_zoom")]
    pub camera_zoom: f32,
    #[serde(default)]
    pub positions: HashMap<String, [f32; 2]>,
}

fn default_zoom() -> f32 {
    1.0
}

impl Default for SpaceLayout {
    fn default() -> Self {
        Self {
            camera_offset_x: 0.0,
            camera_offset_y: 0.0,
            camera_zoom: 1.0,
            positions: HashMap::new(),
        }
    }
}

impl SpaceLayout {
    pub fn path_for_profile(profile_id: Uuid) -> Option<PathBuf> {
        let short = &profile_id.simple().to_string()[..12];
        ProjectDirs::from("dev", "antigravity", "project-manager")
            .map(|d| d.config_dir().join(format!("space_layout_{short}.toml")))
    }

    pub fn load(profile_id: Uuid) -> Self {
        let Some(path) = Self::path_for_profile(profile_id) else {
            return Self::default();
        };
        std::fs::read_to_string(path)
            .ok()
            .and_then(|raw| toml::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, profile_id: Uuid) {
        let Some(path) = Self::path_for_profile(profile_id) else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(serialized) = toml::to_string_pretty(self) {
            let _ = std::fs::write(path, serialized);
        }
    }

    pub fn get_pos(&self, bubble_id: Uuid) -> Option<(f32, f32)> {
        self.positions
            .get(&bubble_id.to_string())
            .map(|&[x, y]| (x, y))
    }
}
