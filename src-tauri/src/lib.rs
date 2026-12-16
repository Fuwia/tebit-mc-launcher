mod config;
mod fabric;
mod launch;
mod manifest;
mod paths;
mod ping;
mod sync;

use config::{LauncherSettings, system_memory_mb};
use launch::{LaunchOutcome, prepare_and_launch, resolve_active_mode, resolve_game_dir};
use manifest::PackManifest;
use paths::DetectedLaunchers;
use ping::ServerStatus;
use serde::{Deserialize, Serialize};
use std::fs;
use sync::{InstalledMod, SyncPlan, SyncProgress};
use tauri::{AppHandle, Emitter};
use tauri_plugin_opener::OpenerExt;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapState {
    pub settings: LauncherSettings,
    pub detected: DetectedLaunchers,
    pub active_mode: config::LaunchMode,
    pub active_game_dir: String,
    pub system_memory_mb: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestCheckResult {
    pub manifest: PackManifest,
    pub plan: SyncPlan,
}

#[tauri::command]
fn get_bootstrap_state() -> BootstrapState {
    let settings = config::load_settings();
    let detected = paths::detect_launchers(
        settings.custom_minecraft_dir.as_deref(),
        settings.custom_prism_instances_dir.as_deref(),
    );
    let active_mode = resolve_active_mode(&settings, &detected);
    let active_game_dir = resolve_game_dir(&settings, &detected)
        .to_string_lossy()
        .into_owned();

    BootstrapState {
        settings,
        detected,
        active_mode,
        active_game_dir,
        system_memory_mb: system_memory_mb(),
    }
}

#[tauri::command]
fn save_settings(settings: LauncherSettings) -> Result<BootstrapState, String> {
    config::save_settings(&settings)?;
    Ok(get_bootstrap_state())
}

#[tauri::command]
async fn check_manifest(manifest_url: Option<String>) -> Result<ManifestCheckResult, String> {
    let settings = config::load_settings();
    let detected = paths::detect_launchers(
        settings.custom_minecraft_dir.as_deref(),
        settings.custom_prism_instances_dir.as_deref(),
    );
    let game_dir = resolve_game_dir(&settings, &detected);
    let url = manifest_url.unwrap_or(settings.manifest_url);

    let manifest = manifest::fetch_manifest(&url).await?;
    let plan = sync::compute_sync_plan(&game_dir, &manifest)?;
    Ok(ManifestCheckResult { manifest, plan })
}

#[tauri::command]
async fn sync_and_launch(
    app: AppHandle,
    launch_game: bool,
) -> Result<LaunchOutcome, String> {
    let mut settings = config::load_settings();
    let detected = paths::detect_launchers(
        settings.custom_minecraft_dir.as_deref(),
        settings.custom_prism_instances_dir.as_deref(),
    );
    let game_dir = resolve_game_dir(&settings, &detected);

    let manifest = manifest::fetch_manifest(&settings.manifest_url).await?;

    let app_clone = app.clone();
    sync::execute_sync(&game_dir, &manifest, move |progress| {
        let _ = app_clone.emit("sync-progress", progress);
    })
    .await?;

    settings.last_synced_version = Some(manifest.pack_version.clone());
    let _ = config::save_settings(&settings);

    if !launch_game {
        let _ = app.emit(
            "sync-progress",
            SyncProgress {
                stage: "done".into(),
                message: "Modlar başarıyla eşitlendi.".into(),
                current: 100,
                total: 100,
                percent: 100.0,
            },
        );
        return Ok(LaunchOutcome {
            used_mode: "sync".into(),
            message: format!("Sürüm {} dosyaları hazır.", manifest.pack_version),
            game_dir: game_dir.to_string_lossy().into_owned(),
        });
    }

    let _ = app.emit(
        "sync-progress",
        SyncProgress {
            stage: "fabric".into(),
            message: format!(
                "Fabric {} ({}) profili hazırlanıyor...",
                manifest.fabric_loader_version, manifest.minecraft_version
            ),
            current: 92,
            total: 100,
            percent: 92.0,
        },
    );

    let outcome = prepare_and_launch(&settings, &detected, &manifest).await?;

    let _ = app.emit(
        "sync-progress",
        SyncProgress {
            stage: "done".into(),
            message: outcome.message.clone(),
            current: 100,
            total: 100,
            percent: 100.0,
        },
    );

    Ok(outcome)
}

#[tauri::command]
async fn ping_server(address: String) -> ServerStatus {
    ping::ping_server(&address).await
}

#[tauri::command]
async fn list_installed_mods(manifest: Option<PackManifest>) -> Vec<InstalledMod> {
    let settings = config::load_settings();
    let detected = paths::detect_launchers(
        settings.custom_minecraft_dir.as_deref(),
        settings.custom_prism_instances_dir.as_deref(),
    );
    let game_dir = resolve_game_dir(&settings, &detected);
    sync::list_installed_mods(&game_dir, manifest.as_ref())
}

#[tauri::command]
fn open_game_folder(app: AppHandle) -> Result<(), String> {
    let settings = config::load_settings();
    let detected = paths::detect_launchers(
        settings.custom_minecraft_dir.as_deref(),
        settings.custom_prism_instances_dir.as_deref(),
    );
    let game_dir = resolve_game_dir(&settings, &detected);
    fs::create_dir_all(&game_dir).map_err(|e| format!("Klasör oluşturulamadı: {e}"))?;
    app.opener()
        .open_path(game_dir.to_string_lossy(), None::<&str>)
        .map_err(|e| format!("Klasör açılamadı: {e}"))?;
    Ok(())
}

#[tauri::command]
fn read_latest_log() -> Result<String, String> {
    let settings = config::load_settings();
    let detected = paths::detect_launchers(
        settings.custom_minecraft_dir.as_deref(),
        settings.custom_prism_instances_dir.as_deref(),
    );
    let game_dir = resolve_game_dir(&settings, &detected);
    let log_path = game_dir.join("logs").join("latest.log");
    if !log_path.is_file() {
        return Err("Henüz oyun logu oluşmamış (logs/latest.log bulunamadı).".to_string());
    }
    let content = fs::read_to_string(&log_path)
        .map_err(|e| format!("Log okunamadı: {e}"))?;
    let lines: Vec<&str> = content.lines().collect();
    let start = lines.len().saturating_sub(150);
    Ok(lines[start..].join("\n"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            get_bootstrap_state,
            save_settings,
            check_manifest,
            sync_and_launch,
            ping_server,
            list_installed_mods,
            open_game_folder,
            read_latest_log
        ])
        .run(tauri::generate_context!())
        .expect("Tebit:MC Launcher başlatılırken hata oluştu");
}
