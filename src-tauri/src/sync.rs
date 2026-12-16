use crate::manifest::{normalize_rel_key, sanitize_rel_path, ManifestFile, PackManifest};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::io::AsyncWriteExt;
use tokio::sync::Semaphore;
use walkdir::WalkDir;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPlan {
    pub to_download: Vec<ManifestFile>,
    pub to_delete: Vec<String>,
    pub up_to_date_count: usize,
    pub total_files: usize,
    pub total_download_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncProgress {
    pub stage: String,
    pub message: String,
    pub current: u64,
    pub total: u64,
    pub percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledMod {
    pub file_name: String,
    pub rel_path: String,
    pub size: u64,
    pub managed: bool,
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("Dosya açılamadı: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Dosya okunamadı: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn is_preserved(rel_key: &str, preserved_paths: &[String]) -> bool {
    preserved_paths.iter().any(|p| {
        let clean = p.trim_end_matches('/').replace('\\', "/");
        rel_key == clean || rel_key.starts_with(&format!("{clean}/"))
    })
}

pub fn compute_sync_plan(game_dir: &Path, manifest: &PackManifest) -> Result<SyncPlan, String> {
    let mut to_download = Vec::new();
    let mut up_to_date_count = 0usize;
    let mut expected_keys = HashSet::new();

    for file in &manifest.files {
        let rel = sanitize_rel_path(&file.path)?;
        let key = normalize_rel_key(&rel);
        expected_keys.insert(key);

        let full_path = game_dir.join(&rel);
        let mut matches = false;
        if full_path.is_file() {
            if let Ok(local_hash) = sha256_file(&full_path) {
                if local_hash.eq_ignore_ascii_case(&file.sha256) {
                    matches = true;
                }
            }
        }

        if matches {
            up_to_date_count += 1;
        } else {
            to_download.push(file.clone());
        }
    }

    let mut to_delete = Vec::new();
    for dir_name in &manifest.managed_dirs {
        let rel_dir = sanitize_rel_path(dir_name)?;
        let full_dir = game_dir.join(&rel_dir);
        if !full_dir.is_dir() {
            continue;
        }
        for entry in WalkDir::new(&full_dir).into_iter().filter_map(Result::ok) {
            if !entry.file_type().is_file() {
                continue;
            }
            if let Ok(rel) = entry.path().strip_prefix(game_dir) {
                let key = normalize_rel_key(rel);
                if !expected_keys.contains(&key) && !is_preserved(&key, &manifest.preserved_paths) {
                    to_delete.push(key);
                }
            }
        }
    }

    let total_download_bytes = to_download.iter().map(|f| f.size).sum();

    Ok(SyncPlan {
        total_files: manifest.files.len(),
        to_download,
        to_delete,
        up_to_date_count,
        total_download_bytes,
    })
}

pub async fn execute_sync<F>(
    game_dir: &Path,
    manifest: &PackManifest,
    on_progress: F,
) -> Result<SyncPlan, String>
where
    F: Fn(SyncProgress) + Send + Sync + 'static,
{
    let emit = Arc::new(on_progress);
    fs::create_dir_all(game_dir).map_err(|e| format!("Oyun klasörü oluşturulamadı: {e}"))?;

    emit(SyncProgress {
        stage: "checking".into(),
        message: "Dosyalar kontrol ediliyor...".into(),
        current: 0,
        total: 100,
        percent: 4.0,
    });

    let plan = compute_sync_plan(game_dir, manifest)?;

    // 1. Clean obsolete files only inside managed_dirs
    if !plan.to_delete.is_empty() {
        emit(SyncProgress {
            stage: "cleaning".into(),
            message: format!("{} eski dosya temizleniyor...", plan.to_delete.len()),
            current: 0,
            total: plan.to_delete.len() as u64,
            percent: 10.0,
        });

        for rel in &plan.to_delete {
            let clean = sanitize_rel_path(rel)?;
            let target = game_dir.join(clean);
            if target.is_file() {
                let _ = fs::remove_file(&target);
            }
        }
    }

    // 2. Download missing or updated files concurrently
    if !plan.to_download.is_empty() {
        let total_bytes = plan.total_download_bytes.max(1);
        let downloaded_bytes = Arc::new(AtomicU64::new(0));
        let client = reqwest::Client::builder()
            .user_agent("TebitMC-Launcher/0.1")
            .timeout(std::time::Duration::from_secs(120))
            .build()
            .map_err(|e| format!("İndirme istemcisi başlatılamadı: {e}"))?;

        let semaphore = Arc::new(Semaphore::new(5));
        let mut handles = Vec::with_capacity(plan.to_download.len());

        for item in plan.to_download.clone() {
            let permit = semaphore
                .clone()
                .acquire_owned()
                .await
                .map_err(|e| format!("Eşzamanlılık hatası: {e}"))?;
            let client = client.clone();
            let game_dir = game_dir.to_path_buf();
            let downloaded_bytes = downloaded_bytes.clone();
            let emit = emit.clone();

            handles.push(tokio::spawn(async move {
                let _permit = permit;
                let rel = sanitize_rel_path(&item.path)?;
                let dest = game_dir.join(&rel);
                if let Some(parent) = dest.parent() {
                    tokio::fs::create_dir_all(parent)
                        .await
                        .map_err(|e| format!("Klasör oluşturulamadı: {e}"))?;
                }

                let label = item
                    .name
                    .clone()
                    .unwrap_or_else(|| {
                        rel.file_name()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_else(|| item.path.clone())
                    });

                let tmp_path = dest.with_extension("tebit_tmp");

                // Support local file:// URLs too for testing
                if let Some(local_src) = item.url.strip_prefix("file://") {
                    let bytes = tokio::fs::read(local_src)
                        .await
                        .map_err(|e| format!("{label} okunamadı: {e}"))?;
                    let hash = hex::encode(Sha256::digest(&bytes));
                    if !hash.eq_ignore_ascii_case(&item.sha256) {
                        return Err(format!("{label} SHA-256 doğrulamasından geçemedi."));
                    }
                    tokio::fs::write(&dest, &bytes)
                        .await
                        .map_err(|e| format!("{label} yazılamadı: {e}"))?;
                    let cur = downloaded_bytes.fetch_add(bytes.len() as u64, Ordering::Relaxed)
                        + bytes.len() as u64;
                    let pct = 12.0 + ((cur as f64 / total_bytes as f64).min(1.0) * 73.0);
                    emit(SyncProgress {
                        stage: "downloading".into(),
                        message: format!("İndiriliyor: {label}"),
                        current: cur,
                        total: total_bytes,
                        percent: pct,
                    });
                    return Ok::<(), String>(());
                }

                let resp = client
                    .get(&item.url)
                    .send()
                    .await
                    .map_err(|e| format!("{label} indirilemedi: {e}"))?;

                if !resp.status().is_success() {
                    return Err(format!(
                        "{label} indirilemedi (HTTP {})",
                        resp.status().as_u16()
                    ));
                }

                let mut tmp_file = tokio::fs::File::create(&tmp_path)
                    .await
                    .map_err(|e| format!("Geçici dosya oluşturulamadı: {e}"))?;
                let mut hasher = Sha256::new();
                let mut stream = resp.bytes_stream();

                while let Some(chunk_res) = stream.next().await {
                    let chunk = chunk_res.map_err(|e| format!("{label} akış hatası: {e}"))?;
                    hasher.update(&chunk);
                    tmp_file
                        .write_all(&chunk)
                        .await
                        .map_err(|e| format!("{label} diske yazılamadı: {e}"))?;

                    let cur = downloaded_bytes.fetch_add(chunk.len() as u64, Ordering::Relaxed)
                        + chunk.len() as u64;
                    let pct = 12.0 + ((cur as f64 / total_bytes as f64).min(1.0) * 73.0);
                    emit(SyncProgress {
                        stage: "downloading".into(),
                        message: format!("İndiriliyor: {label}"),
                        current: cur,
                        total: total_bytes,
                        percent: pct,
                    });
                }

                tmp_file
                    .flush()
                    .await
                    .map_err(|e| format!("{label} kaydedilemedi: {e}"))?;
                drop(tmp_file);

                let digest = hex::encode(hasher.finalize());
                if !digest.eq_ignore_ascii_case(&item.sha256) {
                    let _ = tokio::fs::remove_file(&tmp_path).await;
                    return Err(format!(
                        "{label} SHA-256 doğrulamasından geçemedi (beklenen {}, gelen {})",
                        &item.sha256[..8.min(item.sha256.len())],
                        &digest[..8]
                    ));
                }

                tokio::fs::rename(&tmp_path, &dest)
                    .await
                    .map_err(|e| format!("{label} hedefe taşınamadı: {e}"))?;

                Ok(())
            }));
        }

        for handle in handles {
            let res = handle
                .await
                .map_err(|e| format!("İndirme görevi beklenmedik şekilde sonlandı: {e}"))?;
            res?;
        }
    }

    emit(SyncProgress {
        stage: "done".into(),
        message: "Tüm dosyalar güncel.".into(),
        current: 100,
        total: 100,
        percent: 88.0,
    });

    Ok(plan)
}

pub fn list_installed_mods(
    game_dir: &Path,
    manifest: Option<&PackManifest>,
) -> Vec<InstalledMod> {
    let mods_dir = game_dir.join("mods");
    if !mods_dir.is_dir() {
        return Vec::new();
    }

    let managed_set: HashSet<String> = manifest
        .map(|m| {
            m.files
                .iter()
                .filter_map(|f| sanitize_rel_path(&f.path).ok())
                .map(|p| normalize_rel_key(&p))
                .collect()
        })
        .unwrap_or_default();

    let mut mods = Vec::new();
    if let Ok(entries) = fs::read_dir(&mods_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let file_name = entry.file_name().to_string_lossy().into_owned();
            if !file_name.ends_with(".jar") {
                continue;
            }
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            let rel_path = format!("mods/{file_name}");
            let managed = managed_set.contains(&rel_path);
            mods.push(InstalledMod {
                file_name,
                rel_path,
                size,
                managed,
            });
        }
    }

    mods.sort_by(|a, b| a.file_name.to_lowercase().cmp(&b.file_name.to_lowercase()));
    mods
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::sanitize_rel_path;

    #[test]
    fn rejects_path_traversal() {
        assert!(sanitize_rel_path("../evil.jar").is_err());
        assert!(sanitize_rel_path("mods/../../outside.txt").is_err());
        assert!(sanitize_rel_path("/etc/passwd").is_err());
        assert!(sanitize_rel_path("mods/fabric-api.jar").is_ok());
    }

    #[tokio::test]
    async fn syncs_downloads_deletes_obsolete_and_preserves_user_files() {
        let root = std::env::temp_dir().join(format!("tebit_sync_test_{}", uuid::Uuid::new_v4()));
        let src_dir = root.join("src");
        let game_dir = root.join("game");
        fs::create_dir_all(&src_dir).unwrap();
        fs::create_dir_all(game_dir.join("mods")).unwrap();

        // Source mod file
        let mod_bytes = b"fabric-api-26.3-payload";
        let src_mod = src_dir.join("fabric-api.jar");
        fs::write(&src_mod, mod_bytes).unwrap();
        let mod_hash = sha256_file(&src_mod).unwrap();

        // Existing obsolete mod + preserved user file
        fs::write(game_dir.join("mods/old-removed-mod.jar"), b"old").unwrap();
        fs::write(game_dir.join("options.txt"), b"fov:90").unwrap();

        let manifest = PackManifest {
            pack_version: "1.0.0".into(),
            changelog: "test".into(),
            background_url: None,
            server_address: None,
            minecraft_version: "26.3".into(),
            fabric_loader_version: "0.19.5".into(),
            java_major_version: 25,
            managed_dirs: vec!["mods".into()],
            preserved_paths: vec!["options.txt".into()],
            files: vec![ManifestFile {
                path: "mods/fabric-api.jar".into(),
                sha256: mod_hash,
                size: mod_bytes.len() as u64,
                url: format!("file://{}", src_mod.to_string_lossy()),
                name: Some("fabric-api.jar".into()),
                category: None,
            }],
        };

        let plan = execute_sync(&game_dir, &manifest, |_| {}).await.unwrap();
        assert_eq!(plan.to_download.len(), 1);
        assert_eq!(plan.to_delete, vec!["mods/old-removed-mod.jar".to_string()]);

        assert!(game_dir.join("mods/fabric-api.jar").is_file());
        assert!(!game_dir.join("mods/old-removed-mod.jar").exists());
        assert_eq!(fs::read_to_string(game_dir.join("options.txt")).unwrap(), "fov:90");

        // Second pass should require zero downloads and zero deletions
        let second = compute_sync_plan(&game_dir, &manifest).unwrap();
        assert!(second.to_download.is_empty());
        assert!(second.to_delete.is_empty());
        assert_eq!(second.up_to_date_count, 1);

        let _ = fs::remove_dir_all(&root);
    }
}

