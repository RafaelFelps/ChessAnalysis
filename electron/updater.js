// Atualização do app: consulta a última Release do GitHub, baixa o instalador e o executa
const { app, ipcMain, shell } = require('electron');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn } = require('child_process');
const { Readable } = require('stream');
const { pipeline } = require('stream/promises');

const REPO = 'RafaelFelps/ChessAnalysis';
const LATEST_URL = `https://api.github.com/repos/${REPO}/releases/latest`;
const RELEASES_PAGE = `https://github.com/${REPO}/releases/latest`;

// Versão portátil: não há instalação para substituir, então só abre a página da Release
const isPortable = () => Boolean(process.env.PORTABLE_EXECUTABLE_FILE);

// Compara "1.2.10" com "1.2.9" número a número; ignora o "v" do começo e sufixos como "-beta"
function compareVersions(a, b) {
  const parse = (v) => String(v).replace(/^v/i, '').split('-')[0].split('.').map((n) => parseInt(n, 10) || 0);
  const pa = parse(a);
  const pb = parse(b);
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
    const d = (pa[i] || 0) - (pb[i] || 0);
    if (d) return Math.sign(d);
  }
  return 0;
}

let latest = null; // última Release encontrada pela verificação
let installing = false;

async function checkForUpdate() {
  const r = await fetch(LATEST_URL, {
    headers: { Accept: 'application/vnd.github+json', 'User-Agent': 'ChessAnalysis-updater' },
  });
  if (r.status === 404) throw new Error('Nenhuma versão publicada no GitHub ainda.');
  if (r.status === 403 || r.status === 429) throw new Error('O GitHub limitou as consultas. Tente de novo em alguns minutos.');
  if (!r.ok) throw new Error(`Erro ${r.status} ao consultar o GitHub.`);
  const rel = await r.json();
  const version = String(rel.tag_name || '').replace(/^v/i, '');
  const setup = (rel.assets || []).find((a) => /setup.*\.exe$/i.test(a.name));
  latest = {
    version,
    page: rel.html_url || RELEASES_PAGE,
    setupUrl: setup ? setup.browser_download_url : null,
    setupName: setup ? setup.name : null,
    setupSize: setup ? setup.size : 0,
  };
  return {
    current: app.getVersion(),
    latest: version,
    available: compareVersions(version, app.getVersion()) > 0,
    canInstall: Boolean(latest.setupUrl) && !isPortable() && process.platform === 'win32',
  };
}

async function download(url, dest, size, onProgress) {
  const r = await fetch(url, { headers: { 'User-Agent': 'ChessAnalysis-updater' } });
  if (!r.ok || !r.body) throw new Error(`Erro ${r.status} ao baixar a atualização.`);
  const total = Number(r.headers.get('content-length')) || size || 0;
  let received = 0;
  let lastSent = 0;
  const body = Readable.fromWeb(r.body);
  body.on('data', (chunk) => {
    received += chunk.length;
    const now = Date.now();
    if (total && now - lastSent > 150) {
      lastSent = now;
      onProgress(received / total);
    }
  });
  await pipeline(body, fs.createWriteStream(dest));
  if (total && received < total) throw new Error('O download foi interrompido. Tente de novo.');
  onProgress(1);
}

async function installUpdate(sender) {
  if (installing) throw new Error('A atualização já está em andamento.');
  if (!latest) await checkForUpdate();
  if (isPortable() || process.platform !== 'win32' || !latest.setupUrl) {
    shell.openExternal(latest ? latest.page : RELEASES_PAGE);
    return { opened: true };
  }
  installing = true;
  try {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'analise-de-partidas-'));
    const file = path.join(dir, latest.setupName);
    await download(latest.setupUrl, file, latest.setupSize, (p) => {
      if (!sender.isDestroyed()) sender.send('update:progress', p);
    });
    // Instalação silenciosa no mesmo lugar da atual; "--force-run" reabre o app ao terminar
    const child = spawn(file, ['/S', '--updated', '--force-run'], { detached: true, stdio: 'ignore' });
    child.unref();
    // fecha o app para o instalador conseguir substituir os arquivos
    setTimeout(() => app.quit(), 500);
    return { installing: true };
  } catch (e) {
    installing = false;
    throw e;
  }
}

function registerUpdater() {
  ipcMain.handle('update:version', () => app.getVersion());
  ipcMain.handle('update:check', () => checkForUpdate());
  ipcMain.handle('update:install', (e) => installUpdate(e.sender));
}

module.exports = { registerUpdater, compareVersions };
