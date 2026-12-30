// Aviso mostrado enquanto o portátil se descompacta: imagem fixa com um carregamento animado.
// O electron-builder só aceita uma imagem parada (splashImage) e não permite trocar o script do
// portátil, então este gancho (beforePack) ajusta o modelo dele em node_modules antes do build.
const fs = require('fs');
const path = require('path');

const WIDTH = 500;
const HEIGHT = 200;
const LOADING = { x: 452, y: 152, size: 24 };

const TEMPLATE = path.join(path.dirname(require.resolve('app-builder-lib/package.json')), 'templates', 'nsis', 'portable.nsi');
const MARK = '# aviso animado do ChessAnalysis';

// A janela é criada na thread da interface, que segue livre durante a extração: por isso a animação roda.
// Estilos: 0x88 = sempre visível, fora da barra de tarefas; 0x8000000E = popup com bitmap;
// 0x4000000C = filho com início automático e temporizador. 0x172 define a imagem, 0x467 abre o AVI.
// A janela padrão do NSIS vai para fora da tela, para não aparecer atrás do aviso.
const open = `${MARK}
    File /oname=$PLUGINSDIR\\splash.bmp "\${SPLASH_IMAGE}"
    File /oname=$PLUGINSDIR\\loading.avi "${path.join(__dirname, 'loading.avi')}"
    System::Call 'user32::SetWindowPos(p $HWNDPARENT, p 0, i -32000, i -32000, i 0, i 0, i 0x15)'
    System::Call 'comctl32::InitCommonControlsEx(*l 0x8000000008)'
    System::Call 'user32::GetSystemMetrics(i 0) i.r1'
    System::Call 'user32::GetSystemMetrics(i 1) i.r2'
    IntOp $1 $1 - ${WIDTH}
    IntOp $1 $1 / 2
    IntOp $2 $2 - ${HEIGHT}
    IntOp $2 $2 / 2
    System::Call 'user32::CreateWindowEx(i 0x88, t "STATIC", t "\${PRODUCT_NAME}", i 0x8000000E, i r1, i r2, i ${WIDTH}, i ${HEIGHT}, p 0, p 0, p 0, p 0) p.r3'
    System::Call 'user32::LoadImage(p 0, t "$PLUGINSDIR\\splash.bmp", i 0, i 0, i 0, i 0x10) p.r4'
    SendMessage $3 0x172 0 $4
    System::Call 'user32::CreateWindowEx(i 0, t "SysAnimate32", t "", i 0x4000000C, i ${LOADING.x}, i ${LOADING.y}, i ${LOADING.size}, i ${LOADING.size}, p r3, p 0, p 0, p 0) p.r4'
    SendMessage $4 0x467 0 "STR:$PLUGINSDIR\\loading.avi"
    System::Call 'user32::ShowWindow(p r3, i 5)'
    System::Call 'user32::UpdateWindow(p r3)'
    StrCpy $splashWindow $3
    StrCpy $splashLoading $4`;

// O carregamento só aparece com a interface já respondendo; antes disso seria um quadrado branco
const showLoading = 'ShowWindow $splashLoading 5';

// Só a thread dona pode destruir a janela; WM_CLOSE (0x10) pede isso a ela
const close = 'SendMessage $splashWindow 0x10 0 0';

function replaceOnce(text, from, to) {
  if (text.split(from).length !== 2) throw new Error(`Modelo do portátil mudou no electron-builder; revise ${__filename}`);
  return text.replace(from, () => to);
}

module.exports = async function beforePack(context) {
  if (context.electronPlatformName !== 'win32') return;
  const original = `${TEMPLATE}.original`;
  if (!fs.existsSync(original)) fs.copyFileSync(TEMPLATE, original);
  let text = fs.readFileSync(original, 'utf8').replace(/\r\n/g, '\n');
  text = replaceOnce(text, 'Function .onInit\n', 'Var splashWindow\nVar splashLoading\n\nFunction .onInit\n');
  text = replaceOnce(text, `File /oname=$PLUGINSDIR\\splash.bmp "\${SPLASH_IMAGE}"
    BgImage::SetBg $PLUGINSDIR\\splash.bmp
    BgImage::Redraw`, open);
  text = replaceOnce(text, '    HideWindow\n', `    HideWindow\n    ${showLoading}\n`);
  text = replaceOnce(text, 'BgImage::Destroy', close);
  fs.writeFileSync(TEMPLATE, text);
};
