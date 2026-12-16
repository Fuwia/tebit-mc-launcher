# Tebit:MC Launcher

Minecraft **26.3 (Fabric)** sunucunuz için özel geliştirilmiş, **Windows + Linux** destekli, sade ve hafif mod güncelleyici ve başlatıcı.

## Ne Yapar?
- **Otomatik Mod / Config / Müzik Eşitleme:** GitHub üzerindeki `manifest.json` dosyasını okur, sadece yeni veya değişen dosyaları SHA-256 doğrulamasıyla paralel indirir, çıkardığın eski modları temizler.
- **Oyuncu Ayarlarını Korur:** `options.txt`, `servers.dat`, `screenshots/`, `shaderpacks/` ve `xaero/` klasörlerine asla dokunmaz.
- **Onay Gerektirmeyen Orijinal Başlatma:**
  - **Prism Launcher (Otomatik algılar):** Tek tıkla `Tebit:MC` profilini kurup günceller ve `prismlauncher --launch` ile doğrudan oyuna (hatta direkt sunucuya) bağlanır.
  - **Resmi Minecraft Launcher Köprüsü:** Resmi `meta.fabricmc.net` API'sinden Fabric 26.3 profilini kurar, izole oyun klasörü + RAM ayarıyla `Tebit:MC` profilini `launcher_profiles.json` içine yazar ve Resmi Minecraft Launcher'ı açar.
- **Canlı Sunucu Durumu:** Minecraft SLP TCP pingiyle sunucunun çevrimiçi durumunu, oyuncu sayısını ve gecikmesini gösterir.

---

## 1. Yerelde Çalıştırma & Geliştirme

```bash
pnpm install
pnpm tauri:dev
```

Üretim derlemesi (Linux'ta `.AppImage` / `.deb`, Windows'ta `.exe` üretir):

```bash
pnpm tauri:build
```

---

## 2. Yeni Mod Eklediğinde Tek Komutla Hem Sunucuyu Hem Launcher'ı Güncelle

Yeni `.jar` modlarını `pack-source/mods/` içine atıp (veya çıkardığını silip) tek komut çalıştır:

```bash
pnpm deploy --version 1.0.2 --notes "Yeni mod eklendi" --restart
```

Bu komut tek seferde:
1. Sunucuya yalnızca sunucu/ortak modları yükler (`pack-source/client-only.txt` içindekileri sunucuya atmaz, `pack-source/server-protected.txt` içindeki `TebitFilter`, `Discord-MC-Chat`, `Chunky`, `lithium`, `spark` modlarına dokunmaz) ve sunucuyu yeniden başlatır.
2. Tüm oyuncu modlarını `Fuwia/tebit-mc-pack` GitHub Releases'a yükler ve `manifest.json` dosyasını otomatik günceller.
3. Arkadaşların Tebit:MC Launcher'ı açtığı an yeni sürümü görüp tek tıkla günceller.

---

## 3. Windows + Linux Derlemesini Arkadaşlarına Dağıtma

Bu projeyi kendi GitHub depona push edip bir sürüm etiketi attığında (`.github/workflows/release.yml` sayesinde) GitHub Actions hem **Windows `.exe`** hem **Linux `.AppImage` / `.deb`** paketlerini otomatik oluşturup Releases sayfasına yükler:

```bash
git tag v1.0.0
git push origin v1.0.0
```
