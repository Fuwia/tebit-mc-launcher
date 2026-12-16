use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};

fn default_java_version() -> u32 {
    25
}

fn default_managed_dirs() -> Vec<String> {
    vec!["mods".to_string()]
}

fn default_preserved_paths() -> Vec<String> {
    vec![
        "options.txt".to_string(),
        "servers.dat".to_string(),
        "screenshots".to_string(),
        "shaderpacks".to_string(),
        "xaero".to_string(),
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestFile {
    pub path: String,
    pub sha256: String,
    pub size: u64,
    pub url: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackManifest {
    pub pack_version: String,
    #[serde(default)]
    pub changelog: String,
    #[serde(default)]
    pub background_url: Option<String>,
    #[serde(default)]
    pub server_address: Option<String>,
    pub minecraft_version: String,
    pub fabric_loader_version: String,
    #[serde(default = "default_java_version")]
    pub java_major_version: u32,
    #[serde(default = "default_managed_dirs")]
    pub managed_dirs: Vec<String>,
    #[serde(default = "default_preserved_paths")]
    pub preserved_paths: Vec<String>,
    #[serde(default)]
    pub files: Vec<ManifestFile>,
}

/// Validates and normalizes a relative path from a remote manifest so it can never escape `game_dir`.
pub fn sanitize_rel_path(rel: &str) -> Result<PathBuf, String> {
    let normalized = rel.replace('\\', "/");
    let path = Path::new(&normalized);
    if path.is_absolute() {
        return Err(format!("Manifest mutlak yol içeremez: {rel}"));
    }

    let mut clean = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("Güvensiz manifest yolu reddedildi: {rel}"));
            }
        }
    }

    if clean.as_os_str().is_empty() {
        return Err("Boş manifest dosya yolu".to_string());
    }

    Ok(clean)
}

pub fn normalize_rel_key(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

pub async fn fetch_manifest(url: &str) -> Result<PackManifest, String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err("Manifest adresi boş. Ayarlardan GitHub manifest linkini gir.".to_string());
    }

    let raw = if let Some(local) = trimmed.strip_prefix("file://") {
        tokio::fs::read_to_string(local)
            .await
            .map_err(|e| format!("Yerel manifest okunamadı ({local}): {e}"))?
    } else if Path::new(trimmed).is_file() {
        tokio::fs::read_to_string(trimmed)
            .await
            .map_err(|e| format!("Yerel manifest okunamadı ({trimmed}): {e}"))?
    } else {
        let client = reqwest::Client::builder()
            .user_agent("TebitMC-Launcher/0.1")
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .map_err(|e| format!("HTTP istemcisi başlatılamadı: {e}"))?;

        let resp = client
            .get(trimmed)
            .header("Cache-Control", "no-cache")
            .send()
            .await
            .map_err(|e| format!("Manifest indirilemedi: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!(
                "Manifest sunucusu hata döndürdü (HTTP {})",
                resp.status().as_u16()
            ));
        }

        resp.text()
            .await
            .map_err(|e| format!("Manifest içeriği okunamadı: {e}"))?
    };

    let manifest: PackManifest =
        serde_json::from_str(&raw).map_err(|e| format!("Manifest JSON formatı geçersiz: {e}"))?;

    // Validate every path upfront
    for file in &manifest.files {
        sanitize_rel_path(&file.path)?;
    }
    for dir in &manifest.managed_dirs {
        sanitize_rel_path(dir)?;
    }

    Ok(manifest)
}
