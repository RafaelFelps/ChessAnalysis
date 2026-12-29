// App de desktop: sobe o servidor local dentro do próprio app e abre a interface numa janela
const { app, BrowserWindow, shell, Menu, dialog, net, protocol } = require('electron');
const http = require('http');
const path = require('path');
const { start } = require('../server.js');
const { registerUpdater } = require('./updater.js');

// Endereço fixo da interface: as análises e as preferências ficam salvas por endereço (com a porta),
// então mudar de porta as esconderia.
const APP_PORT = 51730;
const HOST = '127.0.0.1';
const ORIGIN = `http://${HOST}:${APP_PORT}`;

// Uma única instância: abrir de novo só traz a janela existente para frente.
// app.quit() não interrompe este arquivo, por isso o início fica condicionado a ter a trava.
const firstInstance = app.requestSingleInstanceLock();
if (!firstInstance) app.quit();

let win = null;

async function startServer() {
  try {
    await start(APP_PORT, HOST);
  } catch (e) {
    // EADDRINUSE: outro programa usa a porta. EACCES: o Windows a reservou (Hyper-V, WSL e Docker
    // reservam faixas que mudam a cada inicialização) ou outro usuário a ocupa.
    if (!['EADDRINUSE', 'EACCES'].includes(e.code)) throw e;
    redirectOrigin(await start(0, HOST));
  }
}

// O servidor ficou em outra porta: a página continua em ORIGIN, e o app busca cada pedido na porta real
function redirectOrigin(port) {
  protocol.handle('http', (request) => {
    if (!request.url.startsWith(`${ORIGIN}/`)) return net.fetch(request, { bypassCustomProtocolHandlers: true });
    return fetchLocal(port, request.url.slice(ORIGIN.length));
  });
}

// Só há pedidos GET ao servidor local
function fetchLocal(port, urlPath) {
  return new Promise((resolve, reject) => {
    http.get({ host: HOST, port, path: urlPath, agent: false }, (res) => {
      const chunks = [];
      res.on('data', (c) => chunks.push(c));
      res.on('error', reject);
      res.on('end', () => {
        const empty = [204, 304].includes(res.statusCode);
        const headers = { ...res.headers };
        for (const h of ['connection', 'keep-alive', 'transfer-encoding']) delete headers[h];
        resolve(new Response(empty ? null : Buffer.concat(chunks), { status: res.statusCode, headers }));
      });
    }).on('error', reject);
  });
}

async function createWindow() {
  await startServer();

  win = new BrowserWindow({
    width: 1400,
    height: 900,
    minWidth: 420,
    minHeight: 500,
    backgroundColor: '#1f1e1c',
    title: 'Análise de Partidas',
    icon: path.join(__dirname, 'icon.png'),
    autoHideMenuBar: true,
    show: false,
    webPreferences: { contextIsolation: true, sandbox: true, preload: path.join(__dirname, 'preload.js') },
  });
  Menu.setApplicationMenu(null);

  // links externos (ver a partida no chess.com/Lichess) abrem no navegador padrão
  win.webContents.setWindowOpenHandler(({ url }) => {
    if (/^https?:\/\//.test(url)) shell.openExternal(url);
    return { action: 'deny' };
  });
  win.webContents.on('will-navigate', (e, url) => {
    if (!url.startsWith(ORIGIN)) {
      e.preventDefault();
      if (/^https?:\/\//.test(url)) shell.openExternal(url);
    }
  });
  // F12 abre as ferramentas de desenvolvedor; F5/Ctrl+R recarrega
  win.webContents.on('before-input-event', (e, input) => {
    if (input.type !== 'keyDown') return;
    if (input.key === 'F12') win.webContents.toggleDevTools();
    else if (input.key === 'F5' || (input.control && input.key.toLowerCase() === 'r')) win.webContents.reload();
  });

  win.once('ready-to-show', () => win.show());
  await win.loadURL(ORIGIN);
}

app.on('second-instance', () => {
  if (!win) return;
  if (win.isMinimized()) win.restore();
  win.focus();
});

if (firstInstance) app.whenReady().then(() => {
  registerUpdater();
  return createWindow().catch((e) => {
    dialog.showErrorBox('Não foi possível iniciar', String(e && e.message ? e.message : e));
    app.quit();
  });
});

app.on('window-all-closed', () => app.quit());
