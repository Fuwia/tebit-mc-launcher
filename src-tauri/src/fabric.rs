use chrono::Utc;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

pub const OFFICIAL_PROFILE_KEY: &str = "tebit-mc";
pub const PRISM_INSTANCE_FOLDER: &str = "TebitMC";

pub fn fabric_version_id(mc_version: &str, loader_version: &str) -> String {
    format!("fabric-loader-{loader_version}-{mc_version}")
}

/// Fetches the official Fabric version JSON from `meta.fabricmc.net` and installs it into
/// `<minecraft_dir>/versions/fabric-loader-<loader>-<mc>/` just like the official Fabric Installer.
pub async fn ensure_official_fabric_profile(
    minecraft_dir: &Path,
    game_dir: &Path,
    mc_version: &str,
    loader_version: &str,
    ram_mb: u32,
) -> Result<String, String> {
    let version_id = fabric_version_id(mc_version, loader_version);
    let version_dir = minecraft_dir.join("versions").join(&version_id);
    let version_json_path = version_dir.join(format!("{version_id}.json"));

    if !version_json_path.is_file() {
        let url = format!(
            "https://meta.fabricmc.net/v2/versions/loader/{mc_version}/{loader_version}/profile/json"
        );
        let client = reqwest::Client::builder()
            .user_agent("TebitMC-Launcher/0.1")
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .map_err(|e| format!("Fabric istemcisi başlatılamadı: {e}"))?;

        let resp = client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Fabric meta sunucusuna bağlanılamadı: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!(
                "Fabric {loader_version} / MC {mc_version} profili bulunamadı (HTTP {})",
                resp.status().as_u16()
            ));
        }

        let profile_text = resp
            .text()
            .await
            .map_err(|e| format!("Fabric profil JSON okunamadı: {e}"))?;

        // Sanity-parse JSON before writing
        serde_json::from_str::<Value>(&profile_text)
            .map_err(|e| format!("Fabric profil JSON geçersiz: {e}"))?;

        fs::create_dir_all(&version_dir)
            .map_err(|e| format!("Fabric sürüm klasörü oluşturulamadı: {e}"))?;
        fs::write(&version_json_path, profile_text)
            .map_err(|e| format!("Fabric profil dosyası yazılamadı: {e}"))?;
    }

    // Safely update `<minecraft_dir>/launcher_profiles.json`
    fs::create_dir_all(minecraft_dir)
        .map_err(|e| format!(".minecraft klasörü oluşturulamadı: {e}"))?;
    fs::create_dir_all(game_dir)
        .map_err(|e| format!("TebitMC oyun klasörü oluşturulamadı: {e}"))?;

    let profiles_path = minecraft_dir.join("launcher_profiles.json");
    let mut root: Value = if profiles_path.is_file() {
        let raw = fs::read_to_string(&profiles_path)
            .map_err(|e| format!("launcher_profiles.json okunamadı: {e}"))?;
        serde_json::from_str(&raw).unwrap_or_else(|_| json!({ "profiles": {}, "version": 3 }))
    } else {
        json!({ "profiles": {}, "version": 3 })
    };

    if !root.is_object() {
        root = json!({ "profiles": {}, "version": 3 });
    }
    if root.get("profiles").and_then(Value::as_object).is_none() {
        root["profiles"] = json!({});
    }

    let now = Utc::now().to_rfc3339();
    let java_args = format!(
        "-Xmx{ram_mb}M -XX:+UnlockExperimentalVMOptions -XX:+UseG1GC -XX:G1NewSizePercent=20 -XX:G1ReservePercent=20 -XX:MaxGCPauseMillis=50 -XX:G1HeapRegionSize=32M"
    );

    let created = root["profiles"]
        .get(OFFICIAL_PROFILE_KEY)
        .and_then(|p| p.get("created"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| now.clone());

    root["profiles"][OFFICIAL_PROFILE_KEY] = json!({
        "name": "Tebit:MC",
        "type": "custom",
        "created": created,
        "lastUsed": now,
        "lastVersionId": version_id,
        "gameDir": game_dir.to_string_lossy(),
        "javaArgs": java_args,
        "icon": "Bookshelf"
    });

    let serialized = serde_json::to_string_pretty(&root)
        .map_err(|e| format!("launcher_profiles.json oluşturulamadı: {e}"))?;
    fs::write(&profiles_path, serialized)
        .map_err(|e| format!("launcher_profiles.json kaydedilemedi: {e}"))?;

    Ok(version_id)
}

/// Ensures a clean Prism Launcher instance exists with the exact MC + Fabric version & RAM config.
pub fn ensure_prism_instance(
    prism_instances_dir: &Path,
    mc_version: &str,
    loader_version: &str,
    ram_mb: u32,
) -> Result<(), String> {
    let instance_root = prism_instances_dir.join(PRISM_INSTANCE_FOLDER);
    let game_dir = crate::paths::prism_instance_game_dir(prism_instances_dir, PRISM_INSTANCE_FOLDER);
    fs::create_dir_all(&game_dir)
        .map_err(|e| format!("Prism instance klasörü oluşturulamadı: {e}"))?;

    let cfg_path = instance_root.join("instance.cfg");
    let min_ram = (ram_mb / 2).max(1024);
    let cfg_content = format!(
        "[General]\n\
         ConfigVersion=1.2\n\
         InstanceType=OneSix\n\
         name=Tebit:MC\n\
         iconKey=default\n\
         OverrideMemory=true\n\
         MinMemAlloc={min_ram}\n\
         MaxMemAlloc={ram_mb}\n"
    );
    fs::write(&cfg_path, cfg_content)
        .map_err(|e| format!("Prism instance.cfg yazılamadı: {e}"))?;

    let mmc_pack = json!({
        "formatVersion": 1,
        "components": [
            {
                "cachedName": "Minecraft",
                "important": true,
                "uid": "net.minecraft",
                "version": mc_version
            },
            {
                "cachedName": "Intermediary Mappings",
                "cachedRequires": [{ "equals": mc_version, "uid": "net.minecraft" }],
                "cachedVolatile": true,
                "dependencyOnly": true,
                "uid": "net.fabricmc.intermediary",
                "version": mc_version
            },
            {
                "cachedName": "Fabric Loader",
                "cachedRequires": [{ "uid": "net.fabricmc.intermediary" }],
                "uid": "net.fabricmc.fabric-loader",
                "version": loader_version
            }
        ]
    });

    let pack_path = instance_root.join("mmc-pack.json");
    let pack_json = serde_json::to_string_pretty(&mmc_pack)
        .map_err(|e| format!("Prism mmc-pack.json oluşturulamadı: {e}"))?;
    fs::write(&pack_path, pack_json)
        .map_err(|e| format!("Prism mmc-pack.json yazılamadı: {e}"))?;

    Ok(())
}
