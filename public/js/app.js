import { Chess } from '/vendor/chess.js';
import { Engine } from './engine.js';
import {
  parseGame, CLASSES, CLASS_ORDER, formatEval, estimateRating,
  plyFromMove, evaluatePosition, classifyLineMove, packAnalysis, restoreAnalysis,
} from './analysis.js';
import { Board } from './board.js';
import { buildInsights, describeMove } from './insights.js';
import {
  api, lichessApi, normalizeLichess, outcomeFor, openingName, escapeHtml, TIME_CLASS, SITE, LICHESS_SPEED,
} from './sources.js';
import { AnalysisQueue } from './jobs.js';
import { initProfile } from './profile.js';
import { dbGet, dbPut } from './profile-data.js';

const $ = (id) => document.getElementById(id);
const PHASE_NAMES = { opening: 'Abertura', middlegame: 'Meio-jogo', endgame: 'Final' };
const MIN_GAMES = 30;

const state = (window.appState = {
  platform: 'chesscom', // 'chesscom' | 'lichess'
  username: '',
  lichessUntil: null, // paginação do Lichess: busca partidas anteriores a este instante (ms)
  archives: [],
  nextArchive: -1,
  games: [],
  gamesPlatform: 'chesscom', // site da lista carregada (platform muda ao escolher outro na busca)
  filter: 'all',
  game: null,
  fromProfile: false, // a partida aberta veio da aba Perfil (o botão voltar retorna para lá)
  analysisOpen: false, // a aba de onde a partida veio volta para ela, e não para a lista
  gameUser: '', // nick do dono da partida aberta
  ply: 0,
  flipped: false,
  engine: null,
  enginePromise: null,
  engineKind: null,
  runId: 0,
  marks: {}, // setas/círculos do usuário por lance
  lines: [], // variantes criadas pelo usuário (ficam salvas enquanto a partida está aberta)
  line: null, // variante onde o usuário está agora (null = na partida)
});
const board = new Board($('board'));

// ---------------- navegação entre telas ----------------
function show(view) {
  for (const v of ['searchView', 'gamesView', 'analysisView', 'profileView']) $(v).hidden = v !== view;
  const onProfile = view === 'profileView' || (view === 'analysisView' && state.fromProfile);
  $('navGames').classList.toggle('active', !onProfile);
  $('navProfile').classList.toggle('active', onProfile);
  window.scrollTo(0, 0);
}

// ---------------- escolha do site ----------------
function setPlatform(p) {
  state.platform = p;
  document.querySelectorAll('#platformSel .platform').forEach((b) => {
    b.classList.toggle('active', b.dataset.p === p);
    b.setAttribute('aria-checked', b.dataset.p === p);
  });
  $('userInput').placeholder = `Seu nick no ${SITE[p]}`;
  try {
    localStorage.setItem('lastPlatform', p);
    $('userInput').value = localStorage.getItem('lastUser:' + p) || '';
  } catch {}
}
$('platformSel').addEventListener('click', (e) => {
  const b = e.target.closest('.platform');
  if (b) setPlatform(b.dataset.p);
  $('userInput').focus();
});

// ---------------- busca de partidas ----------------
$('searchForm').addEventListener('submit', async (e) => {
  e.preventDefault();
  const username = $('userInput').value.trim().toLowerCase();
  if (!username) return;
  const btn = e.submitter || $('searchForm').querySelector('button');
  btn.disabled = true;
  btn.textContent = 'Buscando…';
  $('searchError').hidden = true;
  try {
    await (state.platform === 'lichess' ? loadLichessPlayer(username) : loadPlayer(username));
    try { localStorage.setItem('lastUser:' + state.platform, username); } catch {}
    if (!state.fromProfile) state.analysisOpen = false;
    show('gamesView');
  } catch (err) {
    $('searchError').textContent = err.message;
    $('searchError').hidden = false;
  } finally {
    btn.disabled = false;
    btn.textContent = 'Buscar partidas';
  }
});

function resetGamesView() {
  state.gamesPlatform = state.platform;
  state.filter = 'all';
  document.querySelectorAll('#filters .chip').forEach((c) => c.classList.toggle('active', c.dataset.f === 'all'));
  // ritmo clássico só existe no Lichess
  document.querySelector('#filters .chip[data-f="classical"]').hidden = state.platform !== 'lichess';
  $('refreshStatus').textContent = '';
  $('delayNote').hidden = state.platform !== 'chesscom';
}

const archivePath = (url) => url.split('/pub/')[1];
const standardGames = (games) => games.filter((g) => g.rules === 'chess' && g.pgn);

async function loadPlayer(username) {
  const { archives } = await api(`player/${encodeURIComponent(username)}/games/archives`);
  if (!archives.length) throw new Error('Esse usuário não tem partidas públicas.');
  resetGamesView();
  state.username = username;
  state.archives = archives.map(archivePath);
  state.nextArchive = state.archives.length - 1;
  state.games = [];
  $('profile').innerHTML = `<div><h2>${escapeHtml(username)}</h2></div>`;
  renderProfile(username);
  await loadMoreGames();
}

async function loadMoreGames() {
  if (state.gamesPlatform === 'lichess') return loadMoreLichessGames();
  $('moreBtn').hidden = true;
  $('gamesStatus').textContent = 'Carregando partidas…';
  const target = state.games.length + MIN_GAMES;
  while (state.games.length < target && state.nextArchive >= 0) {
    const { games } = await api(state.archives[state.nextArchive--]);
    state.games.push(...standardGames(games).sort((a, b) => b.end_time - a.end_time));
  }
  $('gamesStatus').textContent = state.games.length ? '' : 'Nenhuma partida encontrada.';
  $('moreBtn').hidden = state.nextArchive < 0;
  renderGameList();
}
$('moreBtn').addEventListener('click', () =>
  loadMoreGames().catch((err) => ($('gamesStatus').textContent = err.message))
);

// ---------------- atualizar a lista ----------------
// Acrescenta as partidas novas e mantém o filtro e as antigas já carregadas
$('refreshBtn').addEventListener('click', async () => {
  const btn = $('refreshBtn');
  const { games } = state;
  btn.disabled = $('moreBtn').disabled = true;
  btn.textContent = 'Atualizando…';
  $('refreshStatus').textContent = '';
  try {
    const recent = await (state.gamesPlatform === 'lichess' ? recentLichessGames() : recentGames());
    if (state.games !== games) return; // outro jogador foi buscado enquanto isso
    const known = new Set(games.map((g) => g.url));
    const added = recent.filter((g) => !known.has(g.url));
    state.games = [...added, ...games].sort((a, b) => b.end_time - a.end_time);
    if (added.length) $('gamesStatus').textContent = '';
    renderGameList();
    $('refreshStatus').textContent = !added.length
      ? 'Nenhuma partida nova.'
      : added.length === 1 ? '1 partida nova.' : `${added.length} partidas novas.`;
  } catch (err) {
    if (state.games === games) $('refreshStatus').textContent = err.message;
  } finally {
    btn.disabled = $('moreBtn').disabled = false;
    btn.textContent = 'Atualizar';
  }
});

// chess.com: relê o último mês que já estava na lista e os que surgiram depois dele
async function recentGames() {
  const { username, archives: loaded } = state;
  const { archives } = await api(`player/${encodeURIComponent(username)}/games/archives`);
  const last = loaded[loaded.length - 1];
  const newer = archives.map(archivePath).filter((m) => m > last); // terminam em AAAA/MM
  const months = [last, ...newer];
  // um pedido por vez: o chess.com só limita consultas em paralelo
  const recent = [];
  for (const m of months) recent.push(...standardGames((await api(m)).games));
  if (state.archives === loaded) {
    // os meses novos entram no fim, então a posição de "carregar mais antigas" continua válida
    state.archives = [...loaded, ...newer];
    renderProfile(username);
  }
  return recent;
}

// Lichess: lê páginas até encontrar uma partida que já está na lista
async function recentLichessGames() {
  const { username, games } = state;
  const known = new Set(games.map((g) => g.url));
  const user = await lichessApi(`user/${encodeURIComponent(username)}`).catch(() => null); // só para o rating
  const recent = [];
  let until = null;
  for (;;) {
    const list = await lichessPage(username, until);
    const page = list.map(normalizeLichess).filter(Boolean);
    recent.push(...page);
    if (list.length < MIN_GAMES || page.some((g) => known.has(g.url))) break;
    until = list[list.length - 1].createdAt - 1;
  }
  if (user && state.games === games) renderLichessProfile(user);
  return recent;
}

// ---------------- Lichess ----------------
async function loadLichessPlayer(username) {
  const user = await lichessApi(`user/${encodeURIComponent(username)}`);
  if (user.disabled) throw new Error('Essa conta do Lichess foi encerrada.');
  resetGamesView();
  state.username = username;
  state.lichessUntil = null;
  state.nextArchive = 0; // usado só para mostrar/esconder "carregar mais"
  state.games = [];
  renderLichessProfile(user);
  await loadMoreLichessGames();
  if (!state.games.length) throw new Error('Esse usuário não tem partidas públicas.');
}

// Uma página de partidas do Lichess, das mais novas para as mais antigas, a partir de `until` (ms)
function lichessPage(username, until) {
  const params = new URLSearchParams({
    max: MIN_GAMES,
    pgnInJson: 'true',
    clocks: 'true',
    opening: 'true',
    accuracy: 'true',
    evals: 'false',
    perfType: 'ultraBullet,bullet,blitz,rapid,classical,correspondence',
  });
  if (until) params.set('until', until);
  return lichessApi(`games/user/${encodeURIComponent(username)}?${params}`, true);
}

async function loadMoreLichessGames() {
  $('moreBtn').hidden = true;
  $('gamesStatus').textContent = 'Carregando partidas…';
  const list = await lichessPage(state.username, state.lichessUntil);
  if (list.length) state.lichessUntil = list[list.length - 1].createdAt - 1;
  state.games.push(...list.map(normalizeLichess).filter(Boolean));
  state.nextArchive = list.length < MIN_GAMES ? -1 : 0;
  $('gamesStatus').textContent = state.games.length ? '' : 'Nenhuma partida encontrada.';
  $('moreBtn').hidden = state.nextArchive < 0;
  renderGameList();
}

function renderLichessProfile(user) {
  const perfs = user.perfs || {};
  const ratings = ['bullet', 'blitz', 'rapid', 'classical', 'correspondence']
    .filter((k) => perfs[k] && perfs[k].games)
    .map((k) => `<span class="rating">${TIME_CLASS[LICHESS_SPEED[k]] || k} <b>${perfs[k].rating}${perfs[k].prov ? '?' : ''}</b></span>`)
    .join('');
  $('profile').innerHTML = `<div><h2>${escapeHtml(user.username)} <span class="muted small">· Lichess</span></h2><div class="ratings">${ratings}</div></div>`;
}

async function renderProfile(username) {
  try {
    const [p, stats] = await Promise.all([api(`player/${username}`), api(`player/${username}/stats`).catch(() => ({}))]);
    const ratings = ['chess_bullet', 'chess_blitz', 'chess_rapid', 'chess_daily']
      .filter((k) => stats[k] && stats[k].last)
      .map((k) => `<span class="rating">${TIME_CLASS[k.slice(6)]} <b>${stats[k].last.rating}</b></span>`)
      .join('');
    $('profile').innerHTML = `
      ${p.avatar ? `<img src="${p.avatar}" alt="">` : ''}
      <div><h2>${escapeHtml(p.username || username)}</h2><div class="ratings">${ratings}</div></div>`;
  } catch {}
}

function formatTc(tc) {
  if (tc.includes('/')) return `${Math.round(Number(tc.split('/')[1]) / 86400)}d`;
  const [base, inc] = tc.split('+').map(Number);
  return `${base >= 60 ? base / 60 : base + 's'}${inc ? '|' + inc : ''}`;
}

function renderGameList() {
  const u = state.username;
  const list = state.games.filter((g) => state.filter === 'all' || g.time_class === state.filter);
  $('gameList').innerHTML = list
    .map((g) => {
      const i = state.games.indexOf(g);
      const out = outcomeFor(g, u);
      const meWhite = g.white.username.toLowerCase() === u;
      const opp = meWhite ? g.black : g.white;
      const me = meWhite ? g.white : g.black;
      const date = new Date(g.end_time * 1000).toLocaleDateString('pt-BR', { day: '2-digit', month: 'short', year: '2-digit' });
      return `<li class="game ${out}" data-i="${i}">
        <span class="stripe"></span>
        <div class="tc"><b>${formatTc(g.time_control)}</b>${TIME_CLASS[g.time_class] || g.time_class}</div>
        <div class="who">
          <div><span class="dot ${meWhite ? 'w' : 'b'}" title="Você jogou de ${meWhite ? 'brancas' : 'pretas'}"></span>vs <b>${escapeHtml(opp.username)}</b> <span class="muted">(${opp.rating})</span> <span class="muted small">· você ${me.rating}, de ${meWhite ? 'brancas' : 'pretas'}</span></div>
          <div class="opening"><span class="job-tag" hidden></span>${escapeHtml(openingName(g))}</div>
        </div>
        <span class="result-pill">${out === 'win' ? 'Vitória' : out === 'loss' ? 'Derrota' : 'Empate'}</span>
        <span class="date">${date}</span>
      </li>`;
    })
    .join('');
  renderJobTags();
  if (!list.length && state.games.length) $('gamesStatus').textContent = 'Nenhuma partida nesse ritmo — tente carregar partidas mais antigas.';
}

$('gameList').addEventListener('click', (e) => {
  const li = e.target.closest('.game');
  if (li) openGame(state.games[Number(li.dataset.i)]);
});

$('filters').addEventListener('click', (e) => {
  const b = e.target.closest('.chip');
  if (!b) return;
  state.filter = b.dataset.f;
  document.querySelectorAll('#filters .chip').forEach((c) => c.classList.toggle('active', c === b));
  $('gamesStatus').textContent = '';
  renderGameList();
});

// ---------------- análise ----------------
function engineLabel(e) {
  const names = { sf19mt: 'Stockfish 19', sf19: 'Stockfish 19', sf19lite: 'Stockfish 19 Lite', sf18mt: 'Stockfish 18', sf18lite: 'Stockfish 18 Lite', full: 'Stockfish 17.1', lite: 'Stockfish 17.1 Lite' };
  return `${names[e.kind] || 'Stockfish'}, ${e.threads} thread${e.threads > 1 ? 's' : ''}`;
}

// O mesmo motor atende a análise da partida e as linhas de teste (as buscas entram numa fila)
function getEngine(kind = $('engineSel').value) {
  if (state.enginePromise && state.engineKind === kind) return state.enginePromise;
  dropEngine();
  state.engineKind = kind;
  const p = (state.enginePromise = Engine.start(kind, 2).then((e) => {
    if (state.enginePromise !== p) {
      e.terminate();
      throw new Error('motor substituído');
    }
    state.engine = e;
    return e;
  }));
  p.catch(() => {
    if (state.enginePromise === p) state.enginePromise = null;
  });
  return p;
}

function dropEngine() {
  if (state.engine) state.engine.terminate();
  state.engine = null;
  state.enginePromise = null;
}

const analysisKey = (raw, username) => `${raw.url}|${username}`;

function buildGame(raw, username) {
  const game = parseGame(raw.pgn);
  game.raw = raw;
  game.timeClass = raw.time_class;
  game.opening = openingName(raw);
  game.myColor = raw.white.username.toLowerCase() === username ? 'w' : 'b';
  game.outcome = outcomeFor(raw, username);
  // o PGN do Lichess só diz "Normal"/"Time forfeit"; usamos a descrição montada a partir do status
  if (raw.termination) game.headers.Termination = raw.termination;
  return game;
}

// keepView: mantém lance atual, orientação e setas (usado ao reanalisar)
// username/ply/fromProfile: usados pela aba Perfil para abrir a partida de um jogador num lance específico
// ready: análise já feita pelo perfil, usada quando não há uma completa guardada
async function openGame(raw, { keepView = false, username = state.username, ply = 0, fromProfile = false, ready = null } = {}) {
  closeLine();
  // a partida que estava aberta pode seguir em análise: guarda onde o usuário estava nela
  if (state.game) state.game.view = { ply: state.ply, marks: state.marks, lines: state.lines, flipped: state.flipped };

  const job = keepView ? null : queue.find(analysisKey(raw, username));
  const game = job ? job.game : buildGame(raw, username);
  state.game = game;
  state.gameUser = username;
  if (!keepView) {
    const view = game.view || { ply: 0, marks: {}, lines: [], flipped: game.myColor === 'b' };
    state.fromProfile = fromProfile;
    $('backBtn').textContent = fromProfile ? '← Perfil' : '← Partidas';
    state.ply = Math.min(ply || view.ply, game.plies.length);
    state.marks = view.marks;
    state.lines = view.lines;
    state.flipped = view.flipped;
  } else {
    // reanálise: as variantes ficam, mas são avaliadas de novo quando visitadas
    for (const l of state.lines) {
      l.evals = [];
      for (const p of l.moves) p.cls = null;
    }
  }

  $('gameLink').href = raw.url;
  $('gameLink').textContent = `ver no ${SITE[raw.platform || 'chesscom']} ↗`;
  $('summaryTab').innerHTML = '';
  $('movesTab').innerHTML = '';
  $('moveInfo').hidden = true;
  const runId = ++state.runId;
  if (game.evals) showAnalysis();
  else {
    renderProgress();
    renderMoveList();
    update();
  }
  if (!keepView) showOpenGame();
  if (job) return;

  const depth = Number($('depthSel').value);
  const kind = $('engineSel').value;
  if (!keepView) {
    const known = (await savedAnalysis(raw, fromProfile ? null : { kind, depth })) || ready;
    if (runId !== state.runId) return;
    if (known && restoreAnalysis(game, known)) {
      game.analysisInfo = known.info;
      showAnalysis();
      return;
    }
  }
  queue.add({ key: analysisKey(raw, username), game, kind, depth, username, fromProfile });
  renderJobs();
}

// Mostra a partida aberta (state.game) e passa a análise dela para a frente da fila
function showOpenGame() {
  state.analysisOpen = true;
  show('analysisView');
  const job = openJob();
  if (job) {
    queue.prioritize(job);
    if (job.status !== 'running') queue.remove(job); // já terminou: o aviso cumpriu o papel
  }
  renderJobs();
  update();
}

// ---------------- análises em segundo plano ----------------
const queue = new AnalysisQueue({
  getEngine: (kind) => {
    const swap = state.enginePromise && state.engineKind !== kind;
    const engine = getEngine(kind);
    if (swap) analyseLine(); // a variante aberta usava o motor trocado
    return engine;
  },
  dropEngine,
  onChange: () => renderJobs(),
  onFinish: (job) => {
    const { game, kind, depth } = job;
    const open = state.game === game;
    if (job.status === 'done') {
      game.analysisInfo = `${engineLabel(job.engine)} · profundidade ${depth} · ${Math.round(job.ms / 1000)}s`;
      dbPut('analyses', game.raw.url, { ...packAnalysis(game), kind, depth, info: game.analysisInfo })
        .catch((err) => console.warn('Análise não guardada:', err));
      if (open) showAnalysis();
    } else {
      game.stopped = 'Falha na análise: ' + job.error;
    }
    if (open && !$('analysisView').hidden) queue.remove(job);
  },
});

const openJob = () => queue.jobs.find((j) => j.game === state.game);

function cancelJob(job) {
  if (job.status === 'running') job.game.stopped = 'Análise interrompida. Clique em "Analisar novamente" para refazer.';
  queue.remove(job);
}

function jobLabel(job) {
  if (job.status === 'done') return 'Análise pronta';
  if (job.status === 'error') return 'Análise falhou';
  if (queue.first() !== job) return 'Na fila';
  return `Analisando ${Math.floor((job.done / job.total) * 100)}%`;
}

function renderJobs() {
  renderProgress();
  renderJobsBar();
  renderJobTags();
}

// Cartão de andamento na tela da partida
function renderProgress() {
  const game = state.game;
  if (!game) return;
  $('progress').hidden = !!game.evals;
  const job = openJob();
  const running = !!job && job.status === 'running';
  $('progressTrack').hidden = $('stopBtn').hidden = $('progressNote').hidden = !running;
  if (!running) {
    $('progressText').textContent = game.stopped || 'Carregando…';
    return;
  }
  const { done, total, ms, depth, engine } = job;
  $('progressFill').style.width = (done / total) * 100 + '%';
  const eta = done > 2 ? ` · ~${Math.round((ms / 1000 / done) * (total - done))}s restantes` : '';
  $('progressText').textContent = engine
    ? `Analisando posição ${done} de ${total} (profundidade ${depth} · ${engineLabel(engine)})${eta}`
    : 'Carregando o Stockfish…';
}

// Faixa abaixo do topo com as análises que não estão na tela. Cada item é criado uma vez e só
// atualizado depois: recriar durante um clique faria o clique se perder.
const jobEls = new Map();
function renderJobsBar() {
  const onScreen = $('analysisView').hidden ? null : state.game;
  const list = queue.jobs.filter((j) => j.game !== onScreen);
  for (const [job, el] of jobEls) {
    if (list.includes(job)) continue;
    el.remove();
    jobEls.delete(job);
  }
  for (const job of list) {
    let el = jobEls.get(job);
    if (!el) {
      const { raw, myColor } = job.game;
      const opp = (myColor === 'w' ? raw.black : raw.white).username;
      el = document.createElement('div');
      el.className = 'job';
      el.innerHTML = `
        <button type="button" class="job-open"><b></b> <span>vs ${escapeHtml(opp)}</span></button>
        <button type="button" class="job-close">×</button>
        <div class="job-fill"></div>`;
      el.querySelector('.job-open').onclick = () => openJobGame(job);
      el.querySelector('.job-close').onclick = () => cancelJob(job);
      $('jobsBar').append(el);
      jobEls.set(job, el);
    }
    const running = job.status === 'running';
    el.classList.toggle('done', job.status === 'done');
    el.classList.toggle('failed', job.status === 'error');
    el.querySelector('b').textContent = jobLabel(job);
    el.querySelector('.job-open').title = 'Abrir esta partida';
    const close = el.querySelector('.job-close');
    close.title = running ? 'Cancelar a análise' : 'Dispensar o aviso';
    close.setAttribute('aria-label', close.title);
    el.querySelector('.job-fill').style.width = running ? (job.done / job.total) * 100 + '%' : '0';
  }
  $('jobsBar').hidden = !list.length;
}

function openJobGame(job) {
  if (job.game === state.game) return showOpenGame();
  openGame(job.game.raw, { username: job.username, fromProfile: job.fromProfile });
}

// Andamento ao lado das partidas da lista
function renderJobTags() {
  document.querySelectorAll('#gameList .game').forEach((li) => {
    const job = queue.find(analysisKey(state.games[Number(li.dataset.i)], state.username));
    const tag = li.querySelector('.job-tag');
    tag.hidden = !job;
    tag.textContent = job ? jobLabel(job) : '';
  });
}

function showAnalysis() {
  $('progress').hidden = true;
  renderSummary();
  renderMoveList();
  update();
}

// Análise completa já feita desta partida. want = { kind, depth }: só serve se foi com esse motor e profundidade
async function savedAnalysis(raw, want) {
  try {
    const a = await dbGet('analyses', raw.url);
    return a && (!want || (a.kind === want.kind && a.depth === want.depth)) ? a : null;
  } catch {
    return null; // sem armazenamento local: analisa normalmente
  }
}

// Volta para a lista (ou o perfil); a análise em andamento continua em segundo plano
function leaveAnalysis() {
  closeLine();
  state.analysisOpen = false;
  show(state.fromProfile ? 'profileView' : state.games.length ? 'gamesView' : 'searchView');
  renderJobs();
}

// Refaz a análise da partida aberta com o motor/profundidade selecionados agora
$('reanalyzeBtn').addEventListener('click', () => {
  if (!state.game) return;
  const job = openJob();
  if (job) queue.remove(job);
  openGame(state.game.raw, { keepView: true, username: state.gameUser, fromProfile: state.fromProfile });
});
$('stopBtn').addEventListener('click', () => {
  const job = openJob();
  if (job) cancelJob(job);
});
$('backBtn').addEventListener('click', leaveAnalysis);
$('homeBtn').addEventListener('click', () => {
  if (!$('analysisView').hidden) leaveAnalysis();
  show('searchView');
});

// Cada aba lembra a partida aberta nela. Clicar na aba já ativa volta para a lista (ou o perfil).
function goToTab(isProfile, showTab) {
  const here = state.fromProfile === isProfile;
  if (!$('analysisView').hidden && here) return leaveAnalysis();
  if (state.analysisOpen && here) return showOpenGame();
  showTab();
  renderJobs();
}
$('navGames').addEventListener('click', () => {
  goToTab(false, () => show(state.games.length ? 'gamesView' : 'searchView'));
});
$('navProfile').addEventListener('click', () => {
  goToTab(true, () => {
    profile.open(state.username ? { platform: state.platform, username: state.username } : null);
    show('profileView');
  });
});
const profile = initProfile({
  openGame: (raw, username, ply, ready) => openGame(raw, { username, ply, ready, fromProfile: true }),
  animMs: () => Number($('animSel').value),
});

// ---------------- tabuleiro e navegação ----------------
function playerBar(color) {
  const g = state.game;
  const name = color === 'w' ? g.headers.White : g.headers.Black;
  const elo = color === 'w' ? g.headers.WhiteElo : g.headers.BlackElo;
  // relógio após o último lance desta cor até o ply atual
  let clock = null;
  for (let i = state.ply - 1; i >= 0; i--) {
    if (g.plies[i].color === color) {
      clock = g.plies[i].clock;
      break;
    }
  }
  if (clock == null && g.baseTime) clock = g.baseTime;
  const clockTxt = clock != null && g.timeClass !== 'daily' ? `<span class="clock">${fmtClock(clock)}</span>` : '';
  return `<span><span class="dot ${color}"></span>${escapeHtml(name || '?')}<span class="rt">(${elo || '?'})</span></span>${clockTxt}`;
}

function fmtClock(s) {
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = s % 60;
  const ss = s < 20 ? sec.toFixed(1).padStart(4, '0') : String(Math.floor(sec)).padStart(2, '0');
  return h ? `${h}:${String(m).padStart(2, '0')}:${ss}` : `${m}:${ss}`;
}

function update() {
  const g = state.game;
  if (!g) return;
  const line = state.line;
  const ply = line ? line.moves[line.idx - 1] : state.ply ? g.plies[state.ply - 1] : null;
  const fen = currentFen();
  // na linha de teste cada lance é classificado assim que o motor termina
  const analysed = line ? !!(ply && ply.cls) : !!g.evals;

  const arrows = [];
  let badge = null;
  if (ply && analysed) {
    badge = { square: ply.to, cls: ply.cls };
    if (!ply.isBest && ply.bestUci && !['brilliant', 'forced'].includes(ply.cls))
      arrows.push({ from: ply.bestUci.slice(0, 2), to: ply.bestUci.slice(2, 4), color: '#4f9a2f' });
  }
  const marksKey = line ? `linha${line.id}:${line.idx}` : state.ply;
  const marks = (state.marks[marksKey] ||= { arrows: [], circles: [] });
  board.render(fen, { flipped: state.flipped, lastMove: ply, arrows, badge, marks, animMs: Number($('animSel').value) });

  $('topPlayer').innerHTML = playerBar(state.flipped ? 'w' : 'b');
  $('bottomPlayer').innerHTML = playerBar(state.flipped ? 'b' : 'w');

  // barra de avaliação
  const ev = line ? line.evals[line.idx] || null : analysed ? g.evals[state.ply] : null;
  if (line && !ev) $('evalText').textContent = '…';
  else renderEvalBar(ev);

  renderMoveCard(ply, analysed);
  renderLineBox();

  document.querySelectorAll('.tl-mv').forEach((el) => el.classList.toggle('active', !line && Number(el.dataset.ply) === state.ply));
  document.querySelectorAll('.tl-vmv').forEach((el) =>
    el.classList.toggle('active', !!line && Number(el.dataset.line) === line.id && Number(el.dataset.k) === line.idx));
  document.querySelectorAll('.tl-body').forEach((body) => {
    // rola só a lista (scrollIntoView rolaria a página inteira)
    const act = body.querySelector('.tl-mv.active, .tl-vmv.active');
    if (!act || !body.clientHeight) return;
    const top = act.getBoundingClientRect().top - body.getBoundingClientRect().top + body.scrollTop;
    if (top < body.scrollTop || top > body.scrollTop + body.clientHeight - act.offsetHeight)
      body.scrollTop = top - body.clientHeight / 2;
  });
  const cursor = document.querySelector('.graph .cursor');
  if (cursor) cursor.style.left = (state.ply / g.plies.length) * 100 + '%';
}

function renderEvalBar(ev) {
  const white = ev ? ev.win : 50;
  $('evalFill').style.height = white + '%';
  $('evalBar').classList.toggle('flipped', state.flipped);
  // texto fica do lado de quem está melhor, sobre a cor dele
  const whiteAhead = white >= 50;
  $('evalText').textContent = ev ? formatEval(ev).replace(/^[+-]/, '').replace('M', 'M') : '';
  $('evalText').className = whiteAhead !== state.flipped ? 'bottom' : 'top';
  $('evalText').style.color = whiteAhead ? '#333' : '#f2f2f2';
}

// card do lance atual (da partida ou da linha de teste)
function renderMoveCard(ply, analysed) {
  const line = state.line;
  if (line && line.idx && !analysed) {
    $('moveInfo').innerHTML = `
      <div class="title"><span>${ply.moveNumber}${ply.color === 'w' ? '.' : '...'} ${escapeHtml(ply.san)} — lance válido</span></div>
      <p>Avaliando com o Stockfish…</p>`;
    $('moveInfo').style.borderLeftColor = '#5c8bb0';
    $('moveInfo').hidden = false;
    return;
  }
  if (ply && analysed) {
    const c = CLASSES[ply.cls];
    let lineHtml = !ply.isBest && ply.bestLine.length && !['brilliant', 'forced'].includes(ply.cls)
      ? `<div class="line">Melhor linha: ${ply.bestLine.join(' ')} (${formatEval(ply.bestEval)})</div>` : '';
    if (ply.cls === 'brilliant' && ply.brilliantLine?.length)
      lineHtml = `<div class="line">Ideia: ${ply.san} ${ply.brilliantLine.join(' ')}</div>`;
    $('moveInfo').innerHTML = `
      <div class="title">${icon(ply.cls)} <span style="color:${c.color}">${ply.moveNumber}${ply.color === 'w' ? '.' : '...'} ${ply.san} — ${c.label}</span>
      <span class="eval">${formatEval(ply.evalAfter)}</span></div>
      <p>${describeMove(ply)}</p>${lineHtml}`;
    $('moveInfo').style.borderLeftColor = c.color;
    $('moveInfo').hidden = false;
  } else {
    $('moveInfo').hidden = true;
  }
}

// Ir para um lance da partida sai da linha de teste
function goTo(ply) {
  if (!state.game) return;
  closeLine();
  state.ply = Math.max(0, Math.min(state.game.plies.length, ply));
  update();
}

// Vai para a posição k de uma variante (line = null: lance k da partida).
// A posição 0 de uma variante é a posição de onde ela sai, então vai para quem a contém.
function goToNode(line, k) {
  while (line && k <= 0) {
    k = line.base;
    line = line.parent;
  }
  if (!line) return goTo(k);
  const entering = state.line !== line;
  if (entering) closeLine();
  state.line = line;
  state.ply = rootBase(line);
  line.idx = Math.min(line.moves.length, k);
  update();
  if (entering) analyseLine();
}

// Anterior/próximo andam dentro da variante quando o usuário está nela
function step(delta) {
  const line = state.line;
  if (!line) return goTo(state.ply + delta);
  goToNode(line, Math.min(line.moves.length, line.idx + delta));
}

$('firstBtn').onclick = () => goTo(0);
$('prevBtn').onclick = () => step(-1);
$('nextBtn').onclick = () => step(1);
$('lastBtn').onclick = () => goTo(Infinity);
$('flipBtn').onclick = () => {
  state.flipped = !state.flipped;
  update();
};
document.addEventListener('keydown', (e) => {
  if ($('analysisView').hidden || e.target.matches('input, select')) return;
  if (e.key === 'ArrowLeft') step(-1);
  else if (e.key === 'ArrowRight') step(1);
  else if (e.key === 'Escape' && state.line) goTo(rootBase(state.line));
  else if (e.key === 'Home') goTo(0);
  else if (e.key === 'End') goTo(Infinity);
  else if (e.key === 'f' || e.key === 'F') $('flipBtn').click();
  else return;
  e.preventDefault();
});

// ---------------- linhas de teste ----------------
// O usuário move as peças a partir de qualquer lance da partida. Cada lance é validado pelo
// chess.js e depois avaliado e classificado pelo Stockfish, como os lances da partida.
const LINE_TAG = 'linha';
const DEFAULT_HINT = $('boardHint').textContent;
let lineSeq = 0;
let lineRun = 0;
let hintTimer = null;

function gameFen(ply) {
  return ply ? state.game.plies[ply - 1].fenAfter : state.game.startFen;
}

// Variantes formam uma árvore: cada uma sai da posição `base` de quem a contém
// (parent = null: o lance `base` da partida; senão: o lance `base` de outra variante)
function lineFen(line, k) {
  if (!line) return gameFen(k);
  return k ? line.moves[k - 1].fenAfter : lineFen(line.parent, line.base);
}

// lance que levou à posição k (null na posição inicial)
function plyBefore(line, k) {
  if (!line) return k ? state.game.plies[k - 1] : null;
  return k ? line.moves[k - 1] : plyBefore(line.parent, line.base);
}

// avaliação já conhecida da posição k (undefined se ainda não avaliada)
function knownEval(line, k) {
  if (!line) return state.game.evals ? state.game.evals[k] : undefined;
  return line.evals[k] || (k === 0 ? knownEval(line.parent, line.base) : undefined);
}

// lance da partida de onde a variante (ou a variante que a contém) sai
function rootBase(line) {
  while (line.parent) line = line.parent;
  return line.base;
}

// índice absoluto (em meios-lances desde o início) da posição k
function absPly(line, k) {
  return line ? absPly(line.parent, line.base) + k : k;
}

const childLines = (parent, base) => state.lines.filter((l) => l.parent === parent && l.base === base);

function currentFen() {
  return state.line ? lineFen(state.line, state.line.idx) : gameFen(state.ply);
}

function closeLine() {
  if (!state.line) return;
  state.line = null;
  lineRun++;
  if (state.engine) state.engine.stop(LINE_TAG);
}

// Apaga a variante e as que saem dela
function deleteLine(line) {
  const doomed = new Set([line]);
  let grew = true;
  while (grew) {
    grew = false;
    for (const l of state.lines) {
      if (!doomed.has(l) && doomed.has(l.parent)) {
        doomed.add(l);
        grew = true;
      }
    }
  }
  const inside = state.line && doomed.has(state.line);
  state.lines = state.lines.filter((l) => !doomed.has(l));
  for (const key of Object.keys(state.marks)) if ([...doomed].some((l) => key.startsWith(`linha${l.id}:`))) delete state.marks[key];
  renderMoveList();
  if (inside) {
    closeLine();
    goToNode(line.parent, line.base);
  } else update();
}

function boardMsg(text) {
  const el = $('boardHint');
  el.textContent = text;
  el.classList.add('warn');
  clearTimeout(hintTimer);
  hintTimer = setTimeout(() => {
    el.textContent = DEFAULT_HINT;
    el.classList.remove('warn');
  }, 3000);
}

// Lance ilegal: a peça só volta para a casa de origem, sem aviso
board.legalTargets = (sq) => {
  if (!state.game || $('analysisView').hidden) return null;
  const chess = new Chess(currentFen());
  const piece = chess.get(sq);
  if (!piece || piece.color !== chess.turn()) return null;
  return [...new Set(chess.moves({ square: sq, verbose: true }).map((m) => m.to))];
};

board.onMove = async (from, to) => {
  if (!state.game) return;
  const fen = currentFen();
  const chess = new Chess(fen);
  const options = chess.moves({ verbose: true }).filter((m) => m.from === from && m.to === to);
  if (!options.length) return;
  let promotion;
  if (options.some((m) => m.promotion)) {
    promotion = await board.askPromotion(to, chess.turn());
    if (!promotion || currentFen() !== fen) return update();
  }
  playMove(chess.move({ from, to, promotion }));
};

function playMove(m) {
  const g = state.game;
  const uci = m.from + m.to + (m.promotion || '');
  const cur = state.line;
  const k = cur ? cur.idx : state.ply;

  // é o próximo lance de onde o usuário está (na partida ou na variante): só avança
  const next = cur ? cur.moves[k] : g.plies[k];
  if (next && next.uci === uci) return goToNode(cur, k + 1);
  // já existe uma variante que começa com esse lance aqui: entra nela
  const known = childLines(cur, k).find((l) => l.moves[0].uci === uci);
  if (known) return goToNode(known, 1);

  const ply = plyFromMove(m, absPly(cur, k));
  if (cur && k === cur.moves.length) {
    // no fim da variante: continua a mesma variante
    cur.moves.push(ply);
    cur.idx++;
  } else {
    // lance diferente do que veio depois: abre uma variante nova (como no chess.com)
    const line = { id: ++lineSeq, parent: cur, base: k, moves: [ply], evals: [], idx: 1 };
    state.lines.push(line);
    closeLine();
    state.line = line;
    state.ply = rootBase(line);
    showMovesTab();
  }
  renderMoveList();
  update();
  analyseLine();
}

function showMovesTab() {
  document.querySelector('#tabs [data-tab="moves"]').click();
}

// Avalia as posições da linha ainda sem avaliação e classifica os lances
async function analyseLine() {
  const line = state.line;
  if (!line) return;
  const run = ++lineRun;
  const live = () => run === lineRun && state.line === line;
  const depth = Number($('depthSel').value);
  if (state.engine) state.engine.stop(LINE_TAG); // a busca anterior da linha ficou obsoleta
  let engine;
  try {
    engine = await (state.enginePromise || getEngine());
  } catch (err) {
    if (live()) boardMsg('Não foi possível carregar o Stockfish: ' + err.message);
    return;
  }
  for (let k = 0; k <= line.moves.length; k++) {
    if (!live()) return;
    if (!line.evals[k]) {
      const ev = knownEval(line, k) || (await evaluatePosition(engine, lineFen(line, k), depth, LINE_TAG));
      if (!live()) return;
      line.evals[k] = ev;
      if (line.idx === k) update();
    }
    const ply = line.moves[k - 1];
    if (ply && !ply.cls && line.evals[k]) {
      const scored = { ...ply };
      await classifyLineMove(scored, line.evals[k - 1], line.evals[k], plyBefore(line, k - 1), engine, depth);
      if (!live()) return;
      Object.assign(ply, scored);
      renderMoveList();
      update();
    }
  }
}

// Faixa acima do card do lance: de onde a variante sai e como voltar
function renderLineBox() {
  const box = $('lineBox');
  const line = state.line;
  if (!line) {
    box.hidden = true;
    return;
  }
  const base = plyBefore(line, 0);
  const from = base ? `após ${base.moveNumber}${base.color === 'w' ? '.' : '...'} ${escapeHtml(base.san)}` : 'na posição inicial';
  box.innerHTML = `
    <div class="line-head"><b>Variante</b><span class="muted">${from}</span>
      <button type="button" class="ghost small push" id="closeLineBtn" title="Voltar à partida (Esc)">Voltar à partida</button>
      <button type="button" class="ghost small" id="deleteLineBtn" title="Apagar esta variante e as que saem dela">Apagar</button></div>`;
  box.hidden = false;
  $('closeLineBtn').onclick = () => goTo(rootBase(line));
  $('deleteLineBtn').onclick = () => deleteLine(line);
}

// ---------------- abas ----------------
$('tabs').addEventListener('click', (e) => {
  const b = e.target.closest('button');
  if (!b) return;
  document.querySelectorAll('#tabs button').forEach((x) => x.classList.toggle('active', x === b));
  $('summaryTab').hidden = b.dataset.tab !== 'summary';
  $('movesTab').hidden = b.dataset.tab !== 'moves';
  update();
});

function icon(cls) {
  const c = CLASSES[cls];
  return `<span class="icon" style="background:${c.color}" title="${c.label}">${c.symbol}</span>`;
}

// Aba "Lances": todos os lances com o tempo gasto em cada um
function renderMoveList() {
  renderTimeline($('movesTab'));
}

function fmtSpent(s) {
  if (s == null || Number.isNaN(s)) return '—';
  if (s < 60) return `${s.toFixed(1)}s`;
  if (s < 3600) return `${Math.floor(s / 60)}m${String(Math.round(s % 60)).padStart(2, '0')}s`;
  if (s < 86400) return `${Math.floor(s / 3600)}h${String(Math.round((s % 3600) / 60)).padStart(2, '0')}m`;
  return `${Math.floor(s / 86400)}d ${Math.round((s % 86400) / 3600)}h`;
}

// Todos os lances com o tempo gasto em cada um
function renderTimeline(container) {
  const g = state.game;
  const maxSpent = Math.max(1, ...g.plies.map((p) => p.timeSpent || 0));
  const cell = (p) => {
    if (!p) return '<div></div>';
    const pct = p.timeSpent != null ? Math.max(2, (p.timeSpent / maxSpent) * 100) : 0;
    // notação com figura: ícone da peça no lugar da letra (Nf3 -> ♘f3)
    const san = p.piece !== 'p' && !p.san.startsWith('O-O') ? p.san.slice(1) : p.san;
    const cls = g.evals ? CLASSES[p.cls] : null;
    return `<div class="tl-mv ${p.color}" data-ply="${p.index + 1}" title="${p.moveNumber}${p.color === 'w' ? '.' : '...'} ${p.san}${cls ? ' · ' + cls.label : ''} — ${fmtSpent(p.timeSpent)}">
      <span class="tl-san">
        <img class="tl-piece" src="/pieces/${p.color}${p.piece.toUpperCase()}.svg" alt="">
        <span${cls && ['brilliant', 'great', 'inaccuracy', 'mistake', 'miss', 'blunder'].includes(p.cls) ? ` style="color:${cls.color}"` : ''}>${san}</span>
        ${cls ? `<span class="tl-dot" style="background:${cls.color}" title="${cls.label}">${cls.symbol}</span>` : ''}
      </span>
      <span class="tl-meta"><span class="tl-track"><span class="tl-bar" style="width:${pct}%"></span></span><span class="tl-time">${fmtSpent(p.timeSpent)}</span></span>
    </div>`;
  };

  // Variantes aparecem logo abaixo do lance que substituem, como no chess.com.
  // Se a variante troca um lance das brancas, a linha da partida é dividida: "3. e3 …" / variante / "3. … e6".
  const skip = '<div class="tl-skip">…</div>';
  let rows = '';
  for (let i = 0; i < g.plies.length; i++) {
    const p = g.plies[i];
    const num = `<div class="tl-num">${p.moveNumber}.</div>`;
    if (p.color === 'w') {
      const black = g.plies[i + 1];
      const varsW = variationsHtml(null, i);
      if (varsW && black) rows += `${num}${cell(p)}${skip}${varsW}${num}${skip}${cell(black)}`;
      else rows += `${num}${cell(p)}${cell(black)}${varsW}`;
      if (black) rows += variationsHtml(null, i + 1);
      i++;
    } else {
      rows += `${num}<div></div>${cell(p)}${variationsHtml(null, i)}`;
    }
  }
  // variantes jogadas a partir da posição final
  rows += variationsHtml(null, g.plies.length);

  const total = (color) => g.plies.filter((p) => p.color === color && p.timeSpent != null).reduce((a, p) => a + p.timeSpent, 0);
  const count = (color) => g.plies.filter((p) => p.color === color && p.timeSpent != null).length;
  const hasClock = g.plies.some((p) => p.timeSpent != null);
  const foot = hasClock
    ? `<div class="tl-foot">
        <div></div><div><b>${fmtSpent(total('w'))}</b><span>média ${fmtSpent(total('w') / Math.max(1, count('w')))}</span></div>
        <div><b>${fmtSpent(total('b'))}</b><span>média ${fmtSpent(total('b') / Math.max(1, count('b')))}</span></div>
      </div>`
    : '<p class="muted small">Esta partida não tem registro de relógio.</p>';

  const oldBody = container.querySelector('.tl-body');
  const scroll = oldBody ? oldBody.scrollTop : 0; // redesenhar não pode pular a rolagem
  container.innerHTML = `
    <div class="tl-grid tl-labels"><div></div><div><span class="dot w"></span>Brancas</div><div><span class="dot b"></span>Pretas</div></div>
    <div class="tl-grid tl-body">${rows}</div>${foot}`;
  container.querySelector('.tl-body').scrollTop = scroll;
  container.querySelectorAll('.tl-mv').forEach((el) => (el.onclick = () => goTo(Number(el.dataset.ply))));
  const byId = (id) => state.lines.find((l) => l.id === Number(id));
  container.querySelectorAll('.tl-vmv').forEach((el) => (el.onclick = () => goToNode(byId(el.dataset.line), Number(el.dataset.k))));
  container.querySelectorAll('.tl-vdel').forEach((el) => (el.onclick = (e) => {
    e.stopPropagation();
    deleteLine(byId(el.dataset.line));
  }));
}

// Bloco com as variantes que saem da posição `base` (substituem o lance seguinte)
function variationsHtml(parent, base) {
  const lines = childLines(parent, base);
  if (!lines.length) return '';
  return `<div class="tl-vars${parent ? ' nested' : ''}">${lines.map(lineHtml).join('')}</div>`;
}

// Uma variante em linha corrida: "2… f6 3. h3 h5", com as sub-variantes recuadas no meio
function lineHtml(line) {
  let html = '';
  let needNum = true;
  line.moves.forEach((p, i) => {
    if (p.color === 'w') html += `<span class="tl-vnum">${p.moveNumber}.</span>`;
    else if (needNum) html += `<span class="tl-vnum">${p.moveNumber}…</span>`;
    needNum = false;
    const c = p.cls ? CLASSES[p.cls] : null;
    const san = p.piece !== 'p' && !p.san.startsWith('O-O') ? p.san.slice(1) : p.san;
    const piece = p.piece !== 'p' && !p.san.startsWith('O-O') ? `<img class="tl-piece" src="/pieces/${p.color}${p.piece.toUpperCase()}.svg" alt="">` : '';
    const colored = c && ['brilliant', 'great', 'inaccuracy', 'mistake', 'miss', 'blunder'].includes(p.cls) ? ` style="color:${c.color}"` : '';
    const mark = c ? `<span class="tl-dot" style="background:${c.color}" title="${c.label}">${c.symbol}</span>` : '<span class="spin" title="Avaliando…"></span>';
    html += `<button type="button" class="tl-vmv ${p.color}" data-line="${line.id}" data-k="${i + 1}" title="${p.moveNumber}${p.color === 'w' ? '.' : '...'} ${escapeHtml(p.san)}${c ? ' · ' + c.label : ''}">${piece}<span${colored}>${escapeHtml(san)}</span>${mark}</button>`;
    // sub-variantes que trocam este lance aparecem logo depois dele
    const subs = variationsHtml(line, i);
    if (subs) {
      html += subs;
      needNum = true;
    }
  });
  return `<div class="tl-var"><button type="button" class="tl-vdel" data-line="${line.id}" title="Apagar variante">×</button>${html}</div>`;
}

// ---------------- resumo ----------------
// Precisão oficial do site, quando a partida já foi revisada lá (vem na API)
function officialAcc(side) {
  const raw = state.game.raw;
  const a = raw.accuracies && raw.accuracies[side];
  return a != null ? ` · ${SITE[raw.platform || 'chesscom']} ${Number(a).toFixed(1)}` : '';
}

function ratingBlock(summary, realElo) {
  const est = estimateRating(summary, realElo);
  if (est == null) return '<div class="est"><span class="lbl">rating estimado</span><b>—</b><span class="lbl">partida curta</span></div>';
  const real = Number(realElo);
  let diff = '';
  if (real) {
    const d = est - real;
    const cls = d >= 50 ? 'up' : d <= -50 ? 'down' : '';
    diff = `<span class="diff ${cls}">${d > 0 ? '+' : ''}${d} vs. ${real}</span>`;
  }
  return `<div class="est" title="Parte do rating atual do jogador e se ajusta conforme a precisão nesta partida."><span class="lbl">rating estimado</span><b>${est}</b>${diff}</div>`;
}

function renderSummary() {
  const g = state.game;
  const me = g.myColor;
  const ins = buildInsights(g, me, g.outcome);
  const sw = g.summary.w;
  const sb = g.summary.b;
  const accTxt = (a) => (a == null ? '—' : a.toFixed(1));

  const accCards = `
    <div class="acc-row">
      <div class="acc-card ${me === 'w' ? 'me' : ''}"><div class="name"><span class="dot w"></span>${escapeHtml(g.headers.White)}</div><div class="val">${accTxt(sw.accuracy)}</div><div class="lbl">precisão${officialAcc('white')}</div>${ratingBlock(sw, g.headers.WhiteElo)}</div>
      <div class="acc-card ${me === 'b' ? 'me' : ''}"><div class="name"><span class="dot b"></span>${escapeHtml(g.headers.Black)}</div><div class="val">${accTxt(sb.accuracy)}</div><div class="lbl">precisão${officialAcc('black')}</div>${ratingBlock(sb, g.headers.BlackElo)}</div>
    </div>`;

  const counts = `
    <table class="counts">
      <tr><th></th><th>Brancas</th><th>Pretas</th></tr>
      ${CLASS_ORDER.map((k) => `<tr><td><span class="lbl">${icon(k)}<span style="color:${CLASSES[k].color}">${CLASSES[k].label}</span></span></td><td class="n">${sw.counts[k]}</td><td class="n">${sb.counts[k]}</td></tr>`).join('')}
    </table>`;

  const mine = g.summary[me];
  const phases = Object.entries(mine.phases)
    .filter(([, v]) => v.moves > 0 && v.accuracy != null)
    .map(([k, v]) => {
      const col = v.accuracy >= 85 ? '#81b64c' : v.accuracy >= 70 ? '#f0c02e' : '#ee6b5d';
      return `<div class="phase"><span>${PHASE_NAMES[k]}</span><div class="bar"><div style="width:${v.accuracy}%;background:${col}"></div></div><span class="v">${v.accuracy.toFixed(0)}%</span></div>`;
    })
    .join('');

  const li = (arr) => arr.map((t) => `<li>${escapeHtml(t)}</li>`).join('');
  const turning = ins.turningPoint
    ? `<div class="tip" style="border-color:#ca3431"><b>Lance ${ins.turningPoint.moveNumber}${ins.turningPoint.color === 'w' ? '.' : '...'} ${ins.turningPoint.san}</b>${escapeHtml(describeMove(ins.turningPoint))} Sua chance de vitória caiu de ${ins.turningPoint.wBefore.toFixed(0)}% para ${ins.turningPoint.wAfter.toFixed(0)}%.
        <div><button class="ghost small" data-goto="${ins.turningPoint.index + 1}" style="margin-top:6px">Ver posição</button></div></div>`
    : '';

  $('summaryTab').innerHTML = `
    ${accCards}
    ${evalGraph(g)}
    <div class="headline">${escapeHtml(ins.headline)}</div>
    <p class="muted small" style="margin:8px 0 0">${escapeHtml(ins.termination)}${g.opening ? ` · Abertura: ${escapeHtml(g.opening)}` : ''}</p>
    ${g.analysisInfo ? `<p class="muted small" style="margin:2px 0 0">Analisado com ${escapeHtml(g.analysisInfo)}</p>` : ''}
    ${turning ? `<h3>O ponto de virada</h3>${turning}` : ''}
    ${ins.weaknesses.length ? `<h3>Onde você errou</h3><ul class="list bad">${li(ins.weaknesses)}</ul>` : ''}
    ${ins.strengths.length ? `<h3>O que você fez bem</h3><ul class="list good">${li(ins.strengths)}</ul>` : ''}
    <h3>Onde melhorar</h3>
    <div class="tips">${ins.tips.map((t) => `<div class="tip"><b>${escapeHtml(t.title)}</b>${escapeHtml(t.text)}</div>`).join('')}</div>
    ${phases ? `<h3>Sua precisão por fase</h3><div class="phase-bars">${phases}</div>` : ''}
    ${ins.keyMoments.length ? `<h3>Seus momentos-chave</h3><div class="moments">${ins.keyMoments
      .map((m) => `<button class="moment" data-goto="${m.ply.index + 1}">${icon(m.ply.cls)}<span><b>${m.ply.moveNumber}${m.ply.color === 'w' ? '.' : '...'} ${m.ply.san}</b> — ${escapeHtml(m.text)}</span></button>`)
      .join('')}</div>` : ''}
    <h3>Classificação dos lances</h3>
    ${counts}`;

  $('summaryTab').querySelectorAll('[data-goto]').forEach((b) => (b.onclick = () => goTo(Number(b.dataset.goto))));
  const graph = $('summaryTab').querySelector('.graph');
  graph.onclick = (e) => {
    const r = graph.getBoundingClientRect();
    goTo(Math.round(((e.clientX - r.left) / r.width) * g.plies.length));
  };
}

function evalGraph(g) {
  const n = g.plies.length;
  const W = Math.max(n, 1);
  const pts = g.evals.map((e, i) => `${i},${100 - e.win}`).join(' ');
  const markers = g.plies
    .map((p, i) => {
      if (!['blunder', 'mistake', 'miss', 'brilliant', 'great'].includes(p.cls)) return '';
      return `<span class="mk" style="left:${((i + 1) / W) * 100}%;top:${100 - g.evals[i + 1].win}%;background:${CLASSES[p.cls].color}"></span>`;
    })
    .join('');
  return `<div class="graph" title="Clique para ir ao lance">
    <svg viewBox="0 0 ${W} 100" preserveAspectRatio="none">
      <polygon points="0,100 ${pts} ${n},100" fill="#f2f2f2"/>
      <line x1="0" y1="50" x2="${W}" y2="50" stroke="#888" stroke-width="0.6" vector-effect="non-scaling-stroke" stroke-dasharray="3 3"/>
    </svg>${markers}<span class="cursor" style="left:${(state.ply / W) * 100}%"></span></div>`;
}

// lembra as preferências (motor, profundidade, animação)
for (const id of ['depthSel', 'engineSel', 'animSel']) {
  try {
    const v = localStorage.getItem(id);
    if (v && [...$(id).options].some((o) => o.value === v)) $(id).value = v;
  } catch {}
  $(id).addEventListener('change', () => {
    try { localStorage.setItem(id, $(id).value); } catch {}
  });
}

// pré-preenche o último site e usuário (lastUser é a chave antiga, só do chess.com)
try {
  if (!localStorage.getItem('lastUser:chesscom') && localStorage.getItem('lastUser'))
    localStorage.setItem('lastUser:chesscom', localStorage.getItem('lastUser'));
  setPlatform(localStorage.getItem('lastPlatform') === 'lichess' ? 'lichess' : 'chesscom');
} catch {
  setPlatform('chesscom');
}

// ---------------- atualização do app (só no app de desktop) ----------------
const updater = window.appUpdater;
if (updater) {
  let pending = null; // resultado da última verificação com versão nova
  const status = (msg, isError = false) => {
    $('updateStatus').hidden = !msg;
    $('updateStatus').textContent = msg || '';
    $('updateStatus').classList.toggle('error', isError);
  };
  $('updater').hidden = false;
  updater.version().then((v) => ($('appVersion').textContent = `Versão ${v}`));
  updater.onProgress((p) => {
    $('updateProgress').value = p;
    status(`Baixando a atualização... ${Math.round(p * 100)}%`);
  });

  $('updateBtn').addEventListener('click', async () => {
    const btn = $('updateBtn');
    btn.disabled = true;
    let installing = false;
    try {
      if (!pending) {
        status('Procurando atualizações...');
        const info = await updater.check();
        if (!info.available) {
          status(`Você já está na versão mais recente (${info.current}).`);
          return;
        }
        pending = info;
        status(`Nova versão disponível: ${info.latest} (você tem a ${info.current}).`);
        btn.textContent = info.canInstall ? 'Instalar atualização' : 'Baixar atualização';
        return;
      }
      $('updateProgress').hidden = !pending.canInstall;
      const res = await updater.install();
      if (res.installing) {
        installing = true;
        status('Instalando... o app vai fechar e abrir de novo na versão nova.');
      } else {
        status('A página da nova versão foi aberta no navegador.');
      }
    } catch (err) {
      $('updateProgress').hidden = true;
      status(String(err.message || err).replace(/^Error invoking remote method '[^']+': (Error: )?/, ''), true);
    } finally {
      btn.disabled = installing; // durante a instalação o app vai fechar sozinho
    }
  });
}
