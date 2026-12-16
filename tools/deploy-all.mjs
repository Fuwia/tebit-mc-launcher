#!/usr/bin/env node
/**
 * Tebit:MC Tek Komutla Çift Yayın (Sunucu + Tebit:MC Launcher)
 *
 * Kullanım:
 *   pnpm deploy --version 1.0.2 --notes "Yeni mod eklendi" --restart
 *
 * Ne yapar?
 *   1. pack-source/mods (+ server-only-mods) içinden client-only modları eleyip
 *      doğrudan Pterodactyl sunucusunun /mods klasörünü eşitler (korunan sunucu modlarına dokunmaz).
 *   2. pack-source/mods klasörünü tarayıp Fuwia/tebit-mc-pack GitHub Releases'a yükler
 *      ve manifest.json dosyasını otomatik main dalına commit'ler.
 *   3. --restart verildiyse sunucuyu yeniden başlatır.
 */

import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '..');

function loadEnv() {
  for (const name of ['.env.local', '.env']) {
    const p = path.join(ROOT, name);
    if (!fs.existsSync(p)) continue;
    for (const rawLine of fs.readFileSync(p, 'utf8').split(/\r?\n/)) {
      const line = rawLine.trim();
      if (!line || line.startsWith('#')) continue;
      const eq = line.indexOf('=');
      if (eq === -1) continue;
      const k = line.slice(0, eq).trim();
      const v = line.slice(eq + 1).trim().replace(/^['"]|['"]$/g, '');
      if (!process.env[k]) process.env[k] = v;
    }
  }
}

loadEnv();

function readPatterns(filePath) {
  if (!fs.existsSync(filePath)) return [];
  return fs
    .readFileSync(filePath, 'utf8')
    .split(/\r?\n/)
    .map((l) => l.trim().toLowerCase())
    .filter((l) => l && !l.startsWith('#'));
}

function parseArgs(argv) {
  const opts = {
    source: path.join(ROOT, 'pack-source'),
    repo: process.env.TEBIT_PACK_REPO || 'Fuwia/tebit-mc-pack',
    version: '',
    notes: '',
    mc: '26.3',
    fabric: '0.20.1',
    server: 'tebitmc.verisunucu-gameserver.net',
    restart: false,
    skipServer: false,
    skipGithub: false,
  };
  for (let i = 2; i < argv.length; i++) {
    const a = argv[i];
    if (a === '--restart') opts.restart = true;
    else if (a === '--skip-server') opts.skipServer = true;
    else if (a === '--skip-github') opts.skipGithub = true;
    else if ((a === '--version' || a === '-v') && argv[i + 1]) opts.version = argv[++i];
    else if ((a === '--notes' || a === '-n') && argv[i + 1]) opts.notes = argv[++i];
    else if (a === '--repo' && argv[i + 1]) opts.repo = argv[++i];
    else if (a === '--source' && argv[i + 1]) opts.source = path.resolve(argv[++i]);
    else if (a === '--mc' && argv[i + 1]) opts.mc = argv[++i];
    else if (a === '--fabric' && argv[i + 1]) opts.fabric = argv[++i];
    else if (a === '--server' && argv[i + 1]) opts.server = argv[++i];
  }
  return opts;
}

async function pteroFetch(endpoint, init = {}) {
  const base = (process.env.PTERO_PANEL_URL || '').replace(/\/+$/, '');
  const id = (process.env.PTERO_SERVER_ID || '').trim();
  const key = (process.env.PTERO_API_KEY || '').trim();
  const res = await fetch(`${base}/api/client/servers/${id}${endpoint}`, {
    ...init,
    headers: {
      Authorization: `Bearer ${key}`,
      Accept: 'application/json',
      ...(init.headers || {}),
    },
  });
  if (!res.ok) {
    throw new Error(`Pterodactyl API ${res.status}: ${(await res.text()).slice(0, 200)}`);
  }
  return res;
}

async function syncServer(sourceDir, restart) {
  const clientOnly = readPatterns(path.join(sourceDir, 'client-only.txt'));
  const serverProtected = readPatterns(path.join(sourceDir, 'server-protected.txt'));

  const desired = new Map();
  const addDir = (dir, filterClientOnly) => {
    if (!fs.existsSync(dir)) return;
    for (const name of fs.readdirSync(dir)) {
      if (!name.endsWith('.jar')) continue;
      if (filterClientOnly && clientOnly.some((p) => name.toLowerCase().includes(p))) continue;
      const full = path.join(dir, name);
      desired.set(name, { full, size: fs.statSync(full).size });
    }
  };

  addDir(path.join(sourceDir, 'mods'), true);
  addDir(path.join(sourceDir, 'server-only-mods'), false);

  const listJson = await (await pteroFetch('/files/list?directory=%2Fmods')).json();
  const remoteMods = (listJson.data || [])
    .map((x) => x.attributes)
    .filter((f) => f.is_file && f.name.endsWith('.jar'));
  const remoteMap = new Map(remoteMods.map((f) => [f.name, f.size]));

  const toUpload = [];
  for (const [name, info] of desired.entries()) {
    if (remoteMap.get(name) !== info.size) toUpload.push([name, info]);
  }

  const toDelete = remoteMods
    .map((f) => f.name)
    .filter((name) => !desired.has(name))
    .filter((name) => !serverProtected.some((p) => name.toLowerCase().includes(p)))
    .filter((name) => !clientOnly.some((p) => name.toLowerCase().includes(p)));

  console.log(`\n[1/2 Sunucu] ${toUpload.length} yüklenecek, ${toDelete.length} eski mod silinecek.`);

  if (toDelete.length) {
    console.log(`  → Siliniyor: ${toDelete.join(', ')}`);
    await pteroFetch('/files/delete', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ root: '/mods', files: toDelete }),
    });
  }

  for (const [name, info] of toUpload) {
    console.log(`  ↑ Yükleniyor: ${name}`);
    const upJson = await (await pteroFetch('/files/upload')).json();
    const u = new URL(upJson.attributes.url);
    u.searchParams.set('directory', '/mods');
    const form = new FormData();
    form.append('files', new Blob([fs.readFileSync(info.full)]), name);
    const upRes = await fetch(u.toString(), { method: 'POST', body: form });
    if (!upRes.ok) throw new Error(`${name} yüklenemedi (${upRes.status})`);
  }

  console.log('✓ Sunucu /mods güncel.');

  if (restart) {
    console.log('  → Sunucuya restart sinyali gönderiliyor...');
    await pteroFetch('/power', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ signal: 'restart' }),
    });
    console.log('✓ Restart gönderildi.');
  }
}

function publishGithub(opts) {
  console.log(`\n[2/2 Launcher / GitHub] ${opts.repo} → pack-${opts.version} yayınlanıyor...`);
  const manifestPath = path.join(opts.source, 'manifest.json');

  execFileSync(
    'node',
    [
      path.join(ROOT, 'tools/tebit-pack.mjs'),
      'publish',
      '--source',
      opts.source,
      '--version',
      opts.version,
      '--repo',
      opts.repo,
      '--mc',
      opts.mc,
      '--fabric',
      opts.fabric,
      '--server',
      opts.server,
      '--notes',
      opts.notes || `Sürüm ${opts.version} güncellendi.`,
      '--out',
      manifestPath,
    ],
    { stdio: 'inherit' }
  );

  // Update manifest.json directly on GitHub main branch via gh api
  let existingSha = '';
  try {
    existingSha = execFileSync(
      'gh',
      ['api', `repos/${opts.repo}/contents/manifest.json`, '--jq', '.sha'],
      { encoding: 'utf8' }
    ).trim();
  } catch {
    existingSha = '';
  }

  const contentB64 = fs.readFileSync(manifestPath).toString('base64');
  const payload = {
    message: `pack: release ${opts.version}`,
    content: contentB64,
    branch: 'main',
    ...(existingSha ? { sha: existingSha } : {}),
  };

  execFileSync(
    'gh',
    ['api', '--method', 'PUT', `repos/${opts.repo}/contents/manifest.json`, '--input', '-'],
    { input: JSON.stringify(payload), stdio: ['pipe', 'ignore', 'inherit'] }
  );

  console.log(`✓ manifest.json güncellendi → https://raw.githubusercontent.com/${opts.repo}/main/manifest.json`);
}

async function main() {
  const opts = parseArgs(process.argv);
  if (!opts.version) {
    console.error('Kullanım: pnpm deploy --version 1.0.2 --notes "Değişiklik notu" [--restart]');
    process.exit(1);
  }

  if (!opts.skipServer) {
    await syncServer(opts.source, opts.restart);
  }
  if (!opts.skipGithub) {
    publishGithub(opts);
  }

  console.log('\n✓ Tamamlandı! Arkadaşların Tebit:MC Launcher\'ı açtığında güncelleme otomatik görünecek.');
}

main().catch((err) => {
  console.error('Hata:', err.message);
  process.exit(1);
});
