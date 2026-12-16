#!/usr/bin/env node
/**
 * Tebit:MC Pterodactyl Sunucu Yönetim & Mod Senkronizasyon Aracı
 *
 * Kullanım:
 *   pnpm server inspect
 *   pnpm server list /mods
 *   pnpm server read /server.properties
 *   pnpm server sync --source /yol/pack-klasoru [--restart]
 *   pnpm server power restart
 */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PROJECT_ROOT = path.resolve(__dirname, '..');

function loadEnv() {
  for (const name of ['.env.local', '.env']) {
    const p = path.join(PROJECT_ROOT, name);
    if (!fs.existsSync(p)) continue;
    for (const rawLine of fs.readFileSync(p, 'utf8').split(/\r?\n/)) {
      const line = rawLine.trim();
      if (!line || line.startsWith('#')) continue;
      const eq = line.indexOf('=');
      if (eq === -1) continue;
      const key = line.slice(0, eq).trim();
      const val = line.slice(eq + 1).trim().replace(/^['"]|['"]$/g, '');
      if (!process.env[key]) process.env[key] = val;
    }
  }
}

loadEnv();

const PANEL_URL = (process.env.PTERO_PANEL_URL || '').replace(/\/+$/, '');
const SERVER_ID = (process.env.PTERO_SERVER_ID || '').trim();
const API_KEY = (process.env.PTERO_API_KEY || '').trim();

function requireConfig() {
  if (!PANEL_URL || !SERVER_ID || !API_KEY || API_KEY.includes('BURAYA_API')) {
    console.error(
      'Hata: .env dosyasında PTERO_PANEL_URL, PTERO_SERVER_ID ve geçerli PTERO_API_KEY (ptlc_...) tanımlı olmalı.'
    );
    process.exit(1);
  }
}

async function apiFetch(endpoint, init = {}) {
  const url = `${PANEL_URL}/api/client/servers/${SERVER_ID}${endpoint}`;
  const res = await fetch(url, {
    ...init,
    headers: {
      Authorization: `Bearer ${API_KEY}`,
      Accept: 'application/json',
      ...(init.headers || {}),
    },
  });
  if (!res.ok) {
    const body = await res.text().catch(() => '');
    throw new Error(`Pterodactyl API hatası (HTTP ${res.status}): ${body.slice(0, 300)}`);
  }
  return res;
}

async function listDir(dir = '/') {
  const res = await apiFetch(`/files/list?directory=${encodeURIComponent(dir)}`);
  const json = await res.json();
  return (json.data || []).map((entry) => entry.attributes);
}

async function readFile(remotePath) {
  const res = await apiFetch(`/files/contents?file=${encodeURIComponent(remotePath)}`);
  return res.text();
}

async function writeFile(remotePath, content) {
  await apiFetch(`/files/write?file=${encodeURIComponent(remotePath)}`, {
    method: 'POST',
    headers: { 'Content-Type': 'text/plain' },
    body: content,
  });
}

async function deleteFiles(rootDir, fileNames) {
  if (!fileNames.length) return;
  await apiFetch('/files/delete', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ root: rootDir, files: fileNames }),
  });
}

async function uploadFile(remoteDir, localPath) {
  const res = await apiFetch('/files/upload');
  const json = await res.json();
  const signedUrl = json?.attributes?.url;
  if (!signedUrl) throw new Error('Signed upload URL alınamadı.');

  const uploadUrl = new URL(signedUrl);
  uploadUrl.searchParams.set('directory', remoteDir);

  const fileName = path.basename(localPath);
  const bytes = fs.readFileSync(localPath);
  const form = new FormData();
  form.append('files', new Blob([bytes]), fileName);

  const upRes = await fetch(uploadUrl.toString(), {
    method: 'POST',
    body: form,
  });

  if (!upRes.ok) {
    const txt = await upRes.text().catch(() => '');
    throw new Error(`${fileName} yüklenemedi (HTTP ${upRes.status}): ${txt.slice(0, 200)}`);
  }
}

async function sendPower(signal) {
  await apiFetch('/power', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ signal }),
  });
}

async function downloadFile(remotePath, localPath) {
  const res = await apiFetch(`/files/download?file=${encodeURIComponent(remotePath)}`);
  const json = await res.json();
  const signedUrl = json?.attributes?.url;
  if (!signedUrl) throw new Error(`İndirme URL'si alınamadı: ${remotePath}`);

  const dl = await fetch(signedUrl);
  if (!dl.ok) throw new Error(`${remotePath} indirilemedi (HTTP ${dl.status})`);
  const buf = Buffer.from(await dl.arrayBuffer());
  fs.mkdirSync(path.dirname(localPath), { recursive: true });
  fs.writeFileSync(localPath, buf);
}

async function cmdPullMods(destDir, skipPatterns = []) {
  const remoteMods = (await listDir('/mods')).filter((f) => f.is_file && f.name.endsWith('.jar'));
  fs.mkdirSync(destDir, { recursive: true });
  let pulled = 0;
  for (const mod of remoteMods) {
    if (skipPatterns.some((pat) => mod.name.toLowerCase().includes(pat))) continue;
    const dest = path.join(destDir, mod.name);
    if (fs.existsSync(dest) && fs.statSync(dest).size === mod.size) continue;
    console.log(`↓ Sunucudan alınıyor: ${mod.name}`);
    await downloadFile(`/mods/${mod.name}`, dest);
    pulled++;
  }
  console.log(`✓ Sunucudan ${pulled} mod indirildi → ${destDir}`);
}

async function cmdUploadDir(localDir, remoteDir = '/mods') {
  const files = fs.readdirSync(localDir).filter((f) => f.endsWith('.jar'));
  const remoteMods = (await listDir(remoteDir)).filter((f) => f.is_file);
  const remoteMap = new Map(remoteMods.map((f) => [f.name, f.size]));
  let uploaded = 0;
  for (const name of files) {
    const full = path.join(localDir, name);
    const size = fs.statSync(full).size;
    if (remoteMap.get(name) === size) {
      console.log(`= Zaten güncel: ${name}`);
      continue;
    }
    console.log(`↑ Yükleniyor: ${name} (${(size / 1024).toFixed(1)} KB)`);
    await uploadFile(remoteDir, full);
    uploaded++;
  }
  console.log(`✓ ${uploaded} yeni/güncel mod ${remoteDir} klasörüne yüklendi.`);
}

async function cmdInspect() {
  const res = await apiFetch('');
  const meta = (await res.json())?.attributes || {};
  const statusRes = await apiFetch('/resources');
  const resources = (await statusRes.json())?.attributes || {};

  console.log(`Sunucu: ${meta.name || SERVER_ID}`);
  console.log(`Durum:  ${resources.current_state || 'bilinmiyor'}`);

  const rootFiles = await listDir('/');
  const hasMods = rootFiles.some((f) => f.name === 'mods' && !f.is_file);

  console.log('\nKök dizindeki önemli dosyalar:');
  for (const f of rootFiles.filter((x) => x.name.endsWith('.jar') || x.name === 'server.properties' || x.name === 'mods' || x.name === 'config')) {
    console.log(`  - ${f.name}${f.is_file ? ` (${(f.size / 1024).toFixed(1)} KB)` : '/'}`);
  }

  if (hasMods) {
    const mods = (await listDir('/mods')).filter((f) => f.is_file && f.name.endsWith('.jar'));
    console.log(`\nSunucudaki modlar (${mods.length}):`);
    for (const m of mods.sort((a, b) => a.name.localeCompare(b.name))) {
      console.log(`  - ${m.name} (${(m.size / 1024).toFixed(1)} KB)`);
    }
  } else {
    console.log('\n/mods klasörü henüz yok.');
  }

  try {
    const props = await readFile('/server.properties');
    const interesting = ['motd', 'gamemode', 'online-mode', 'max-players', 'white-list', 'enforce-whitelist', 'level-name', 'view-distance', 'simulation-distance', 'server-port'];
    console.log('\nserver.properties özeti:');
    for (const line of props.split(/\r?\n/)) {
      if (!line || line.startsWith('#')) continue;
      const [k] = line.split('=');
      if (interesting.includes(k)) console.log(`  ${line}`);
    }
  } catch {
    console.log('\nserver.properties okunamadı.');
  }
}

async function cmdSync(args) {
  let source = '';
  let restart = false;
  let clientOnlyPatterns = [];

  for (let i = 0; i < args.length; i++) {
    if (args[i] === '--source' || args[i] === '-s') source = args[++i] || '';
    else if (args[i] === '--restart') restart = true;
    else if (args[i] === '--client-only') {
      clientOnlyPatterns = (args[++i] || '')
        .split(',')
        .map((s) => s.trim().toLowerCase())
        .filter(Boolean);
    }
  }

  if (!source) {
    console.error('Kullanım: pnpm server sync --source <klasör> [--client-only iris,sodium] [--restart]');
    process.exit(1);
  }

  const localModsDir = path.join(path.resolve(source), 'mods');
  if (!fs.existsSync(localModsDir)) {
    console.error(`Hata: ${localModsDir} bulunamadı.`);
    process.exit(1);
  }

  // Optional client-only.txt inside source root
  const clientOnlyFile = path.join(path.resolve(source), 'client-only.txt');
  if (fs.existsSync(clientOnlyFile)) {
    for (const line of fs.readFileSync(clientOnlyFile, 'utf8').split(/\r?\n/)) {
      const clean = line.trim().toLowerCase();
      if (clean && !clean.startsWith('#')) clientOnlyPatterns.push(clean);
    }
  }

  const localFiles = fs
    .readdirSync(localModsDir)
    .filter((name) => name.endsWith('.jar'))
    .filter((name) => !clientOnlyPatterns.some((pat) => name.toLowerCase().includes(pat)));

  const localMap = new Map(
    localFiles.map((name) => [name, fs.statSync(path.join(localModsDir, name)).size])
  );

  const remoteMods = (await listDir('/mods')).filter((f) => f.is_file && f.name.endsWith('.jar'));
  const remoteMap = new Map(remoteMods.map((f) => [f.name, f.size]));

  const toUpload = localFiles.filter((name) => remoteMap.get(name) !== localMap.get(name));
  const toDelete = remoteMods.map((f) => f.name).filter((name) => !localMap.has(name));

  console.log(`Sunucu mod karşılaştırması: ${toUpload.length} yüklenecek, ${toDelete.length} silinecek.`);

  if (toDelete.length) {
    console.log(`→ Siliniyor: ${toDelete.join(', ')}`);
    await deleteFiles('/mods', toDelete);
  }

  for (const name of toUpload) {
    console.log(`→ Yükleniyor: ${name}`);
    await uploadFile('/mods', path.join(localModsDir, name));
  }

  console.log('✓ Sunucu /mods klasörü eşitlendi.');

  if (restart) {
    console.log('→ Sunucu yeniden başlatılıyor...');
    await sendPower('restart');
    console.log('✓ Yeniden başlatma sinyali gönderildi.');
  }
}

async function main() {
  const [cmd, ...rest] = process.argv.slice(2);
  if (!cmd) {
    console.log(`Tebit:MC Sunucu Aracı
  pnpm server inspect
  pnpm server list [/mods]
  pnpm server read /server.properties
  pnpm server sync --source <klasör> [--client-only iris,sodium] [--restart]
  pnpm server power <start|stop|restart>`);
    process.exit(0);
  }

  requireConfig();

  if (cmd === 'inspect') {
    await cmdInspect();
  } else if (cmd === 'list') {
    const items = await listDir(rest[0] || '/');
    for (const f of items) {
      console.log(`${f.is_file ? 'FILE' : 'DIR '}  ${f.name}${f.is_file ? ` (${f.size} B)` : ''}`);
    }
  } else if (cmd === 'read') {
    if (!rest[0]) throw new Error('Dosya yolu belirt (ör. /server.properties)');
    console.log(await readFile(rest[0]));
  } else if (cmd === 'write') {
    if (!rest[0] || !rest[1]) throw new Error('Kullanım: pnpm server write <uzak-yol> <yerel-dosya>');
    await writeFile(rest[0], fs.readFileSync(rest[1], 'utf8'));
    console.log(`✓ ${rest[0]} güncellendi.`);
  } else if (cmd === 'sync') {
    await cmdSync(rest);
  } else if (cmd === 'upload-dir') {
    if (!rest[0]) throw new Error('Kullanım: pnpm server upload-dir <yerel-klasör> [/mods]');
    await cmdUploadDir(path.resolve(rest[0]), rest[1] || '/mods');
  } else if (cmd === 'delete') {
    if (rest.length < 2) throw new Error('Kullanım: pnpm server delete <dizin> <dosya1> [dosya2...]');
    await deleteFiles(rest[0], rest.slice(1));
    console.log(`✓ ${rest[0]} içinden ${rest.length - 1} dosya silindi.`);
  } else if (cmd === 'pull-mods') {
    if (!rest[0]) throw new Error('Kullanım: pnpm server pull-mods <hedef-klasör> [skip1,skip2]');
    const skips = (rest[1] || '')
      .split(',')
      .map((s) => s.trim().toLowerCase())
      .filter(Boolean);
    await cmdPullMods(path.resolve(rest[0]), skips);
  } else if (cmd === 'logs') {
    const lines = Number(rest[0]) || 120;
    const text = await readFile('/logs/latest.log');
    console.log(text.split(/\r?\n/).slice(-lines).join('\n'));
  } else if (cmd === 'power') {
    const sig = rest[0];
    if (!['start', 'stop', 'restart', 'kill'].includes(sig)) {
      throw new Error('Geçerli sinyaller: start, stop, restart, kill');
    }
    await sendPower(sig);
    console.log(`✓ Power sinyali gönderildi: ${sig}`);
  } else {
    throw new Error(`Bilinmeyen komut: ${cmd}`);
  }
}

main().catch((err) => {
  console.error('Hata:', err.message);
  process.exit(1);
});
