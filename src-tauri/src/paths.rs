use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedLaunchers {
    pub prism_installed: bool,
    pub prism_command: Option<String>,
    pub prism_instances_dir: Option<String>,
    pub official_installed: bool,
    pub official_command: Option<String>,
    pub minecraft_dir: String,
    pub tebit_data_dir: String,
    pub tebit_instance_dir: String,
}

pub fn app_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("TebitMC")
    }
    #[cfg(not(target_os = "windows"))]
    {
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("tebit-mc")
    }
}

pub fn instance_dir() -> PathBuf {
    app_data_dir().join("instance")
}

pub fn config_path() -> PathBuf {
    app_data_dir().join("settings.json")
}

pub fn default_minecraft_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".minecraft")
    }
    #[cfg(not(target_os = "windows"))]
    {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        let native = home.join(".minecraft");
        if native.exists() {
            return native;
        }
        let flatpak = home.join(".var/app/com.mojang.Minecraft/.minecraft");
        if flatpak.exists() {
            return flatpak;
        }
        native
    }
}

fn find_in_path(binary: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(binary);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn detect_prism() -> (Option<String>, Option<PathBuf>) {
    #[cfg(target_os = "windows")]
    {
        let mut cmd: Option<String> = find_in_path("prismlauncher.exe")
            .map(|p| p.to_string_lossy().into_owned());

        if cmd.is_none() {
            let candidates = [
                dirs::data_local_dir().map(|d| d.join("Programs/PrismLauncher/prismlauncher.exe")),
                Some(PathBuf::from(r"C:\Program Files\PrismLauncher\prismlauncher.exe")),
                Some(PathBuf::from(r"C:\Program Files (x86)\PrismLauncher\prismlauncher.exe")),
            ];
            for c in candidates.into_iter().flatten() {
                if c.is_file() {
                    cmd = Some(c.to_string_lossy().into_owned());
                    break;
                }
            }
        }

        let instances = dirs::data_dir()
            .map(|d| d.join("PrismLauncher").join("instances"))
            .filter(|p| p.exists() || cmd.is_some());

        (cmd, instances)
    }

    #[cfg(not(target_os = "windows"))]
    {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));

        if let Some(bin) = find_in_path("prismlauncher") {
            let instances = dirs::data_local_dir()
                .unwrap_or_else(|| home.join(".local/share"))
                .join("PrismLauncher/instances");
            return (Some(bin.to_string_lossy().into_owned()), Some(instances));
        }

        // Check Flatpak Prism Launcher
        let flatpak_dir = home.join(".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher");
        if flatpak_dir.exists() && find_in_path("flatpak").is_some() {
            return (
                Some("flatpak:org.prismlauncher.PrismLauncher".to_string()),
                Some(flatpak_dir.join("instances")),
            );
        }

        (None, None)
    }
}

pub fn detect_official_launcher() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        let candidates = [
            PathBuf::from(r"C:\XboxGames\Minecraft Launcher\Content\Minecraft.exe"),
            PathBuf::from(r"C:\Program Files (x86)\Minecraft Launcher\MinecraftLauncher.exe"),
            PathBuf::from(r"C:\Program Files\Minecraft Launcher\MinecraftLauncher.exe"),
        ];
        for c in candidates {
            if c.is_file() {
                return Some(c.to_string_lossy().into_owned());
            }
        }
        // Windows Store / URI protocol fallback always available when installed
        if default_minecraft_dir().exists() {
            return Some("uri:minecraft".to_string());
        }
        None
    }

    #[cfg(not(target_os = "windows"))]
    {
        if let Some(bin) = find_in_path("minecraft-launcher") {
            return Some(bin.to_string_lossy().into_owned());
        }
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        if home.join(".var/app/com.mojang.Minecraft").exists() && find_in_path("flatpak").is_some() {
            return Some("flatpak:com.mojang.Minecraft".to_string());
        }
        None
    }
}

pub fn detect_launchers(
    custom_mc_dir: Option<&str>,
    custom_prism_instances_dir: Option<&str>,
) -> DetectedLaunchers {
    let (prism_cmd, detected_prism_dir) = detect_prism();
    let prism_dir = custom_prism_instances_dir
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .or(detected_prism_dir);

    let official_cmd = detect_official_launcher();
    let mc_dir = custom_mc_dir
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(default_minecraft_dir);

    DetectedLaunchers {
        prism_installed: prism_cmd.is_some(),
        prism_command: prism_cmd,
        prism_instances_dir: prism_dir.map(|p| p.to_string_lossy().into_owned()),
        official_installed: official_cmd.is_some() || mc_dir.exists(),
        official_command: official_cmd,
        minecraft_dir: mc_dir.to_string_lossy().into_owned(),
        tebit_data_dir: app_data_dir().to_string_lossy().into_owned(),
        tebit_instance_dir: instance_dir().to_string_lossy().into_owned(),
    }
}

/// Resolves the Prism instance's inner Minecraft directory (`.minecraft` or `minecraft`).
pub fn prism_instance_game_dir(prism_instances_dir: &Path, instance_folder: &str) -> PathBuf {
    let base = prism_instances_dir.join(instance_folder);
    let legacy = base.join("minecraft");
    if legacy.exists() {
        return legacy;
    }
    base.join(".minecraft")
}
