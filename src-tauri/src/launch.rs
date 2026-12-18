use crate::config::{LaunchMode, LauncherSettings};
use crate::fabric::{ensure_official_fabric_profile, ensure_prism_instance, PRISM_INSTANCE_FOLDER};
use crate::manifest::PackManifest;
use crate::paths::{self, DetectedLaunchers};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchOutcome {
    pub used_mode: String,
    pub message: String,
    pub game_dir: String,
}

pub fn resolve_active_mode(settings: &LauncherSettings, detected: &DetectedLaunchers) -> LaunchMode {
    match settings.launch_mode {
        LaunchMode::Prism => LaunchMode::Prism,
        LaunchMode::Official => LaunchMode::Official,
        LaunchMode::Auto => {
            if detected.prism_installed {
                LaunchMode::Prism
            } else {
                LaunchMode::Official
            }
        }
    }
}

pub fn resolve_game_dir(settings: &LauncherSettings, detected: &DetectedLaunchers) -> PathBuf {
    match resolve_active_mode(settings, detected) {
        LaunchMode::Prism => {
            if let Some(dir) = &detected.prism_instances_dir {
                return paths::prism_instance_game_dir(PathBuf::from(dir).as_path(), PRISM_INSTANCE_FOLDER);
            }
            paths::instance_dir()
        }
        LaunchMode::Official | LaunchMode::Auto => paths::instance_dir(),
    }
}

pub async fn prepare_and_launch(
    settings: &LauncherSettings,
    detected: &DetectedLaunchers,
    manifest: &PackManifest,
) -> Result<LaunchOutcome, String> {
    let mode = resolve_active_mode(settings, detected);

    match mode {
        LaunchMode::Prism => {
            let cmd_spec = detected.prism_command.as_deref().ok_or_else(|| {
                "Prism Launcher bulunamadı. Ayarlardan Resmi Minecraft Launcher moduna geçebilir veya Prism kurabilirsin.".to_string()
            })?;
            let instances_dir = detected
                .prism_instances_dir
                .as_deref()
                .map(PathBuf::from)
                .ok_or_else(|| "Prism instances klasörü bulunamadı.".to_string())?;

            ensure_prism_instance(
                &instances_dir,
                &manifest.minecraft_version,
                &manifest.fabric_loader_version,
                settings.ram_mb,
            )?;

            let mut args: Vec<String> = vec!["--launch".into(), PRISM_INSTANCE_FOLDER.into()];
            if settings.quick_play_server {
                if let Some(addr) = manifest.server_address.as_deref().filter(|s| !s.trim().is_empty()) {
                    args.push("--server".into());
                    args.push(addr.trim().to_string());
                }
            }

            spawn_command(cmd_spec, &args)?;

            let game_dir = paths::prism_instance_game_dir(&instances_dir, PRISM_INSTANCE_FOLDER);
            Ok(LaunchOutcome {
                used_mode: "prism".into(),
                message: "Oyun Prism Launcher üzerinden doğrudan başlatılıyor...".into(),
                game_dir: game_dir.to_string_lossy().into_owned(),
            })
        }
        LaunchMode::Official | LaunchMode::Auto => {
            let mc_dir = PathBuf::from(&detected.minecraft_dir);
            let game_dir = paths::instance_dir();

            ensure_official_fabric_profile(
                &mc_dir,
                &game_dir,
                &manifest.minecraft_version,
                &manifest.fabric_loader_version,
                settings.ram_mb,
            )
            .await?;

            if let Some(cmd_spec) = detected.official_command.as_deref() {
                spawn_command(cmd_spec, &[])?;
                Ok(LaunchOutcome {
                    used_mode: "official".into(),
                    message: "Modlar eşitlendi! Resmi Minecraft Launcher açılıyor — \"Tebit:MC\" profiliyle Oyna'ya bas.".into(),
                    game_dir: game_dir.to_string_lossy().into_owned(),
                })
            } else {
                Ok(LaunchOutcome {
                    used_mode: "official".into(),
                    message: "Modlar ve \"Tebit:MC\" profili hazırlandı! Şimdi Resmi Minecraft Launcher'ı açıp Oyna'ya basabilirsin.".into(),
                    game_dir: game_dir.to_string_lossy().into_owned(),
                })
            }
        }
    }
}

fn clean_host_env(cmd: &mut Command) {
    // When running inside a Linux AppImage, bundled Ubuntu libraries in LD_LIBRARY_PATH
    // break host binaries like `flatpak` or native `prismlauncher`.
    #[cfg(target_os = "linux")]
    {
        for var in [
            "LD_LIBRARY_PATH",
            "LD_PRELOAD",
            "APPIMAGE",
            "APPDIR",
            "OWD",
            "QT_PLUGIN_PATH",
            "GIO_MODULE_DIR",
            "GSETTINGS_SCHEMA_DIR",
        ] {
            cmd.env_remove(var);
        }
    }
}

fn spawn_command(cmd_spec: &str, extra_args: &[String]) -> Result<(), String> {
    if let Some(app_id) = cmd_spec.strip_prefix("flatpak:") {
        let mut cmd = Command::new("flatpak");
        clean_host_env(&mut cmd);
        cmd.arg("run").arg(app_id);
        for arg in extra_args {
            cmd.arg(arg);
        }
        cmd.spawn()
            .map_err(|e| format!("Flatpak uygulaması başlatılamadı ({app_id}): {e}"))?;
        return Ok(());
    }

    #[cfg(target_os = "windows")]
    if cmd_spec == "uri:minecraft" {
        Command::new("cmd")
            .args(["/C", "start", "", "minecraft:"])
            .spawn()
            .map_err(|e| format!("Resmi Minecraft Launcher açılamadı: {e}"))?;
        return Ok(());
    }

    let mut cmd = Command::new(cmd_spec);
    clean_host_env(&mut cmd);
    for arg in extra_args {
        cmd.arg(arg);
    }
    cmd.spawn()
        .map_err(|e| format!("Başlatıcı açılamadı ({cmd_spec}): {e}"))?;
    Ok(())
}
