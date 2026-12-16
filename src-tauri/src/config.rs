use crate::paths;
use serde::{Deserialize, Serialize};
use std::fs;
use sysinfo::System;

/// Live `tebit-mc-pack` GitHub raw manifest URL
pub const DEFAULT_MANIFEST_URL: &str =
    "https://raw.githubusercontent.com/Fuwia/tebit-mc-pack/main/manifest.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LaunchMode {
    Auto,
    Prism,
    Official,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherSettings {
    pub manifest_url: String,
    pub ram_mb: u32,
    pub launch_mode: LaunchMode,
    pub quick_play_server: bool,
    pub custom_minecraft_dir: Option<String>,
    pub custom_prism_instances_dir: Option<String>,
    pub last_synced_version: Option<String>,
}

impl Default for LauncherSettings {
    fn default() -> Self {
        let total_mb = system_memory_mb();
        let recommended_ram = if total_mb >= 15000 {
            6144
        } else if total_mb >= 7500 {
            4096
        } else {
            3072
        };

        Self {
            manifest_url: DEFAULT_MANIFEST_URL.to_string(),
            ram_mb: recommended_ram,
            launch_mode: LaunchMode::Auto,
            quick_play_server: true,
            custom_minecraft_dir: None,
            custom_prism_instances_dir: None,
            last_synced_version: None,
        }
    }
}

pub fn system_memory_mb() -> u32 {
    let mut sys = System::new();
    sys.refresh_memory();
    (sys.total_memory() / (1024 * 1024)).min(u32::MAX as u64) as u32
}

pub fn load_settings() -> LauncherSettings {
    let path = paths::config_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(parsed) = serde_json::from_str::<LauncherSettings>(&raw) {
            return parsed;
        }
    }
    LauncherSettings::default()
}

pub fn save_settings(settings: &LauncherSettings) -> Result<(), String> {
    let path = paths::config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Ayar klasörü oluşturulamadı: {e}"))?;
    }
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("Ayarlar serileştirilemedi: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("Ayarlar kaydedilemedi: {e}"))?;
    Ok(())
}
