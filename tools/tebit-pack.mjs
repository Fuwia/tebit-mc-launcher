#!/usr/bin/env node
/**
 * Tebit:MC Admin Pack CLI
 *
 * Yerel mod/config/müzik klasörünü tarar, SHA-256 hash'lerini hesaplar,
 * manifest.json üretir ve istenirse GitHub Releases'a tek komutla yükler.
 *
 * Kullanım örnekleri:
 *   node tools/tebit-pack.mjs build --source ./pack-files --version 1.0.0 --local --out ./manifest.json
 *   node tools/tebit-pack.mjs publish --source ./pack-files --version 1.0.0 --repo kullanici/tebit-mc-pack --server play.tebitmc.com --notes "İlk sürüm"
 */

import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';

function parseArgs(argv) {
  const cmd = argv[2];
  const opts = {
    source: '',
    version: '1.0.0',
    repo: '',
    mc: '26.3',
    fabric: '0.20.1',
    java: 25,
    server: 'tebitmc.verisunucu-gameserver.net',
    background: '',
    notes: '',
    dirs: ['mods'],
    out: 'manifest.json',
    local: false,
  };

  for (let i = 3; i < argv.length; i++) {
    const key = argv[i];
    if (key === '--local') {
      opts.local = true;
      continue;
    }
    const val = argv[i + 1];
    if (val === undefined) break;
    switch (key) {
      case '--source':
      case '-s':
        opts.source = val;
        i++;
        break;
      case '--version':
      case '-v':
        opts.version = val;
        i++;
        break;
      case '--repo':
      case '-r':
        opts.repo = val;
        i++;
        break;
      case '--mc':
        opts.mc = val;
        i++;
        break;
      case '--fabric':
        opts.fabric = val;
        i++;
        break;
      case '--java':
        opts.java = Number(val) || 25;
        i++;
        break;
      case '--server':
        opts.server = val;
        i++;
        break;
      case '--background':
        opts.background = val;
        i++;
        break;
      case '--notes':
      case '-n':
        opts.notes = val;
        i++;
        break;
      case '--dirs':
        opts.dirs = val
          .split(',')
          .map((d) => d.trim().replace(/^\/+|\/+$/g, ''))
          .filter(Boolean);
        i++;
        break;
      case '--out':
      case '-o':
        opts.out = val;
        i++;
        break;
      default:
        break;
    }
  }
  return { cmd, opts };
}

function sha256File(filePath) {
  const hash = crypto.createHash('sha256');
  hash.update(fs.readFileSync(filePath));
  return hash.digest('hex');
}

function walkDir(dir) {
  const results = [];
  if (!fs.existsSync(dir)) return results;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      results.push(...walkDir(full));
    } else if (entry.isFile() && !entry.name.startsWith('.')) {
      results.push(full);
    }
  }
  return results;
}

function assetNameFor(relPath) {
  return relPath.replace(/[\\/]/g, '__');
}

function printUsage() {
  console.log(`Tebit:MC Pack CLI

Komutlar:
  build     manifest.json dosyası üretir (yerel test veya manuel yükleme için)
  publish   manifest.json üretir ve GitHub Releases'a (gh CLI ile) yayınlar

Parametreler:
  --source, -s <klasör>      İçinde mods/ (ve opsiyonel config/, music/) bulunan klasör
  --version, -v <sürüm>      Paket sürümü (ör. 1.0.0)
  --repo, -r <sahip/repo>    GitHub paket deposu (ör. emir/tebit-mc-pack)
  --mc <sürüm>               Minecraft sürümü (varsayılan: 26.3)
  --fabric <sürüm>           Fabric Loader sürümü (varsayılan: 0.19.5)
  --server <ip:port>         Sunucu adresi (canlı ping & otomatik bağlantı için)
  --background <url>         Launcher arka plan görseli URL'i (opsiyonel)
  --notes, -n <metin>        Sürüm notu
  --dirs <d1,d2>             Yönetilen klasörler (varsayılan: mods)
  --out, -o <yol>            manifest.json çıkış yolu (varsayılan: manifest.json)
  --local                    GitHub yerine file:// URL'leri üretir (yerel test için)
`);
}

function main() {
  const { cmd, opts } = parseArgs(process.argv);
  if (!cmd || !['build', 'publish'].includes(cmd) || !opts.source) {
    printUsage();
    process.exit(cmd ? 1 : 0);
  }

  if (cmd === 'publish' && !opts.repo) {
    console.error('Hata: publish komutu için --repo <kullanici/tebit-mc-pack> gerekli.');
    process.exit(1);
  }

  if (!opts.local && !opts.repo) {
    console.error('Hata: --repo <kullanici/tebit-mc-pack> veya --local belirtmelisin.');
    process.exit(1);
  }

  const sourceRoot = path.resolve(opts.source);
  if (!fs.existsSync(sourceRoot)) {
    console.error(`Hata: Kaynak klasör bulunamadı: ${sourceRoot}`);
    process.exit(1);
  }

  const tag = `pack-${opts.version}`;
  const files = [];
  const uploadStaging = [];

  for (const dir of opts.dirs) {
    const absDir = path.join(sourceRoot, dir);
    const found = walkDir(absDir);
    for (const absFile of found) {
      const rel = path.relative(sourceRoot, absFile).replace(/\\/g, '/');
      const stat = fs.statSync(absFile);
      const sha256 = sha256File(absFile);
      const assetName = assetNameFor(rel);

      const url = opts.local
        ? `file://${absFile}`
        : `https://github.com/${opts.repo}/releases/download/${tag}/${encodeURIComponent(assetName)}`;

      files.push({
        path: rel,
        name: path.basename(absFile),
        sha256,
        size: stat.size,
        url,
      });

      uploadStaging.push({ absFile, assetName });
    }
  }

  files.sort((a, b) => a.path.localeCompare(b.path));

  const manifest = {
    packVersion: opts.version,
    changelog: opts.notes || `Sürüm ${opts.version} güncellendi.`,
    backgroundUrl: opts.background || null,
    serverAddress: opts.server || null,
    minecraftVersion: opts.mc,
    fabricLoaderVersion: opts.fabric,
    javaMajorVersion: opts.java,
    managedDirs: opts.dirs,
    preservedPaths: ['options.txt', 'servers.dat', 'screenshots', 'shaderpacks', 'xaero'],
    files,
  };

  const outPath = path.resolve(opts.out);
  fs.mkdirSync(path.dirname(outPath), { recursive: true });
  fs.writeFileSync(outPath, JSON.stringify(manifest, null, 2) + '\n', 'utf8');

  console.log(`✓ ${files.length} dosya tarandı → ${outPath}`);

  if (cmd === 'publish') {
    const tmpDir = fs.mkdtempSync(path.join(osTempDir(), 'tebit-pack-'));
    try {
      const assetPaths = [];
      for (const item of uploadStaging) {
        const staged = path.join(tmpDir, item.assetName);
        fs.copyFileSync(item.absFile, staged);
        assetPaths.push(staged);
      }

      console.log(`→ GitHub Release oluşturuluyor (${opts.repo} · ${tag})...`);
      execFileSync(
        'gh',
        [
          'release',
          'create',
          tag,
          ...assetPaths,
          '--repo',
          opts.repo,
          '--title',
          `Tebit:MC Pack ${opts.version}`,
          '--notes',
          manifest.changelog,
        ],
        { stdio: 'inherit' }
      );
      console.log(`✓ Release yayınlandı! Şimdi ${outPath} dosyasını ${opts.repo} reposunun main dalına push edebilirsin.`);
    } finally {
      fs.rmSync(tmpDir, { recursive: true, force: true });
    }
  }
}

function osTempDir() {
  return process.env.TMPDIR || process.env.TEMP || '/tmp';
}

main();
