// Aba Perfil: escolha das partidas, análise em massa e telas do relatório
import { Chess } from '/vendor/chess.js';
import { Board } from './board.js';
import { escapeHtml, TIME_CLASS, SITE } from './sources.js';
import { CLASS_KEYS, playerCounts, fetchLastGames, dbGet, dbPut, dbDelete, dbAll } from './profile-data.js';
import { EnginePool, digestGame, digestKey, buildPuzzles } from './profile-analysis.js';
import { buildReport, buildPlan, THEMES } from './profile-report.js';

const $ = (id) => document.getElementById(id);
const PUZZLES = 30;
const MIN_FOR_REPORT = 5;
const PHASES = { opening: 'Abertura', middlegame: 'Meio-jogo', endgame: 'Final' };
const DEPTHS = [[10, 'Rápida'], [12, 'Normal'], [14, 'Profunda']];

const fmtDate = (s) => new Date(s * 1000).toLocaleDateString('pt-BR', { day: '2-digit', month: 'short', year: 'numeric' });
const moveNo = (e) => `${e.moveNumber}${e.color === 'w' ? '.' : '...'}`;
const classNames = (list) => CLASS_KEYS.filter((k) => list.includes(k)).map((k) => TIME_CLASS[k]).join(' + ');
const store = {
  get: (k) => { try { return localStorage.getItem(k); } catch { return null; } },
  set: (k, v) => { try { localStorage.setItem(k, v); } catch {} },
};

// openGame(raw, nick, lance, análise pronta): abre a partida; animMs(): velocidade da animação
export function initProfile({ openGame, animMs }) {
  let platform = 'chesscom';
  let user = '';
  let job = null; // análise em andamento
  let current = null; // relatório aberto: { saved, digests, report }
  let tab = 'losses';
  let board = null;
  let puzzle = null; // { index, state: 'play' | 'right' | 'shown', wrong }

  // ---------------- escolha do jogador ----------------
  function setPlatform(p) {
    platform = p;
    $('pfPlatform').querySelectorAll('.platform').forEach((b) => {
      b.classList.toggle('active', b.dataset.p === p);
      b.setAttribute('aria-checked', b.dataset.p === p);
    });
    $('pfUser').placeholder = `Seu nick no ${SITE[p]}`;
  }

  function clearPlayer() {
    user = '';
    $('pfOptions').hidden = true;
    $('pfError').hidden = true;
  }

  $('pfPlatform').addEventListener('click', (e) => {
    const b = e.target.closest('.platform');
    if (!b || job) return;
    setPlatform(b.dataset.p);
    $('pfUser').value = store.get('lastUser:' + platform) || '';
    clearPlayer();
  });
  $('pfUser').addEventListener('input', clearPlayer);

  function showError(msg) {
    $('pfError').textContent = msg;
    $('pfError').hidden = !msg;
  }

  $('pfForm').addEventListener('submit', async (e) => {
    e.preventDefault();
    if (job) return;
    const name = $('pfUser').value.trim().toLowerCase();
    if (!name) return;
    const site = platform;
    showError('');
    $('pfFind').disabled = true;
    try {
      const counts = await playerCounts(site, name);
      // o usuário pode ter trocado o nick ou o site enquanto a busca rodava
      if (site !== platform || name !== $('pfUser').value.trim().toLowerCase()) return;
      if (!Object.keys(counts).length) throw new Error('Esse usuário não tem partidas públicas.');
      user = name;
      store.set('lastUser:' + site, name);
      renderOptions(counts);
    } catch (err) {
      showError(err.message);
    } finally {
      $('pfFind').disabled = false;
    }
  });

  function renderOptions(counts) {
    const keys = CLASS_KEYS.filter((k) => counts[k]);
    const most = [...keys].sort((a, b) => counts[b] - counts[a])[0];
    const radio = (name, value, label, checked) =>
      `<label class="pf-opt"><input type="radio" name="${name}" value="${value}"${checked ? ' checked' : ''}><span>${label}</span></label>`;
    $('pfOptions').innerHTML = `
      <fieldset><legend>Quais ritmos analisar?</legend>
        ${keys.map((k) => `<label class="pf-opt"><input type="checkbox" name="pfClass" value="${k}"${k === most ? ' checked' : ''}><span>${TIME_CLASS[k]} <small>${counts[k].toLocaleString('pt-BR')}</small></span></label>`).join('')}
      </fieldset>
      <fieldset><legend>Quantas partidas?</legend>${[50, 100, 300].map((n) => radio('pfMax', n, `Últimas ${n}`, n === 300)).join('')}</fieldset>
      <fieldset><legend>Profundidade</legend>${DEPTHS.map(([d, l]) => radio('pfDepth', d, l, d === 12)).join('')}</fieldset>
      <button type="button" class="primary" id="pfStart">Analisar perfil</button>
      <p class="muted small">Com mais de um ritmo marcado, são as últimas partidas somando todos eles. A primeira análise leva alguns minutos; as próximas só avaliam as partidas novas.</p>`;
    $('pfOptions').hidden = false;
    $('pfStart').onclick = start;
  }

  // ---------------- análise ----------------
  function progress(text, share) {
    $('pfProgressText').textContent = text;
    if (share != null) $('pfProgressFill').style.width = `${Math.round(share * 100)}%`;
  }

  async function start() {
    const val = (name) => [...$('pfOptions').querySelectorAll(`[name=${name}]:checked`)].map((i) => i.value);
    const classes = val('pfClass');
    if (!classes.length) return showError('Escolha pelo menos um ritmo.');
    const max = Number(val('pfMax')[0]);
    const depth = Number(val('pfDepth')[0]);
    const site = platform;
    const name = user;
    const me = (job = { stopped: false, pool: null });
    showError('');
    $('pfOptions').hidden = true;
    $('pfSaved').hidden = true;
    $('pfFind').disabled = $('pfUser').disabled = true;
    $('pfStop').disabled = false;
    $('pfProgress').hidden = false;
    progress('Buscando partidas…', 0);
    try {
      const games = await fetchLastGames(site, name, classes, max, (n) => progress(`Buscando partidas… ${n} de ${max}`, n / max), () => me.stopped);
      if (me.stopped) return;
      if (games.length < MIN_FOR_REPORT) throw new Error(`Só encontrei ${games.length} partida(s) nesse ritmo. São necessárias pelo menos ${MIN_FOR_REPORT}.`);

      const digests = new Array(games.length);
      const pending = [];
      for (let i = 0; i < games.length; i++) {
        const known = await dbGet('digests', digestKey(games[i], name, depth));
        // resumos de versões antigas não têm as avaliações: refaz para a partida abrir na hora
        if (known?.evals) digests[i] = known;
        else pending.push(i);
      }
      progress('Carregando o Stockfish…', 0);
      me.pool = await EnginePool.create();
      if (me.stopped) return;
      const cached = games.length - pending.length;
      const cache = new Map();
      const t0 = performance.now();
      let done = 0;
      let failed = 0;
      const tick = () => {
        const left = done >= 5 ? ((performance.now() - t0) / done) * (pending.length - done) / 1000 : null;
        const eta = left == null ? '' : left >= 90 ? ` · cerca de ${Math.round(left / 60)} min restantes` : ` · cerca de ${Math.max(5, Math.ceil(left / 5) * 5)} s restantes`;
        progress(`Analisando partidas: ${cached + done} de ${games.length}${eta}`, (cached + done) / games.length);
      };
      tick();
      await me.pool.map(pending, async (engine, i) => {
        try {
          digests[i] = await digestGame(engine, games[i], name, depth, cache);
          await dbPut('digests', digestKey(games[i], name, depth), digests[i]);
        } catch (err) {
          failed++; // PGN que não deu para ler: segue sem ela
          console.warn('Partida ignorada:', games[i].url, err);
        }
        done++;
        if (!me.stopped) tick();
      });
      if (me.stopped) return;
      const ok = digests.filter((g) => g && g.moves > 0);
      if (ok.length < MIN_FOR_REPORT) throw new Error('Não consegui analisar partidas suficientes para montar o perfil.');

      progress('Montando os puzzles dos seus erros…', 0);
      const report = buildReport(ok);
      const puzzles = await buildPuzzles(me.pool, ok, PUZZLES, (n, t) => !me.stopped && progress(`Montando os puzzles dos seus erros: ${n} de ${t}`, n / t));
      if (me.stopped) return;

      const id = [site, name, [...classes].sort().join('+')].join(':');
      const old = await dbGet('reports', id);
      const saved = {
        id, platform: site, username: name, classes, depth, createdAt: Date.now(), failed,
        digestKeys: digests.filter(Boolean).map((g) => digestKey(g, name, depth)),
        summary: { games: report.games, losses: report.losses },
        puzzles,
        plan: buildPlan(report.focuses, puzzles),
        // puzzles já resolvidos continuam marcados; o plano começa do zero
        progress: { puzzles: old?.progress.puzzles || {}, days: {} },
      };
      await dbPut('reports', id, saved);
      current = { saved, digests: ok, report };
      tab = 'losses';
      renderReport();
    } catch (err) {
      if (!me.stopped) {
        console.error(err);
        showError(err.message);
      }
    } finally {
      me.pool?.close();
      if (job === me) finish();
    }
  }

  function finish() {
    job = null;
    $('pfProgress').hidden = true;
    $('pfSaved').hidden = false;
    $('pfFind').disabled = $('pfUser').disabled = false;
    $('pfOptions').hidden = !user;
    renderSaved();
  }

  $('pfStop').addEventListener('click', () => {
    if (!job) return;
    job.stopped = true;
    job.pool?.close(); // as buscas em andamento não respondem mais
    finish();
  });

  // ---------------- relatórios salvos ----------------
  async function renderSaved() {
    let list = [];
    try {
      list = (await dbAll('reports')).sort((a, b) => b.createdAt - a.createdAt);
    } catch (err) {
      console.warn('IndexedDB indisponível:', err);
    }
    $('pfSaved').innerHTML = list.length
      ? `<h3>Análises salvas</h3><div class="pf-saved">${list
          .map((r) => `<div class="pf-saved-row"><button type="button" class="moment" data-open="${escapeHtml(r.id)}"><span><b>${escapeHtml(r.username)}</b> · ${SITE[r.platform]} · ${classNames(r.classes)}<br><small class="muted">${r.summary.games} partidas · ${fmtDate(r.createdAt / 1000)}</small></span></button><button type="button" class="ghost small" data-del="${escapeHtml(r.id)}">Apagar</button></div>`)
          .join('')}</div>`
      : '';
  }

  // Apagar só no segundo clique, para não perder o plano por engano; sem confirmar, o botão volta ao normal
  function confirmed(btn) {
    if (btn.dataset.sure) return true;
    const label = btn.textContent;
    btn.dataset.sure = '1';
    btn.textContent = 'Confirmar exclusão';
    btn.classList.add('danger');
    setTimeout(() => {
      delete btn.dataset.sure;
      btn.textContent = label;
      btn.classList.remove('danger');
    }, 4000);
    return false;
  }

  // Apaga o relatório (com plano e puzzles) e as avaliações que nenhum outro relatório usa
  async function removeReport(id) {
    const all = await dbAll('reports');
    const used = new Set(all.filter((r) => r.id !== id).flatMap((r) => r.digestKeys));
    const mine = all.find((r) => r.id === id)?.digestKeys || [];
    await dbDelete('reports', id);
    for (const key of mine) if (!used.has(key)) await dbDelete('digests', key);
    if (current?.saved.id === id) {
      current = null;
      puzzle = null;
    }
  }

  $('pfSaved').addEventListener('click', async (e) => {
    const del = e.target.closest('[data-del]');
    if (del) {
      if (!confirmed(del)) return;
      try {
        await removeReport(del.dataset.del);
      } catch (err) {
        showError('Não foi possível apagar a análise: ' + err.message);
      }
      return renderSaved();
    }
    const open = e.target.closest('[data-open]');
    if (!open || job) return;
    showError('');
    try {
      const saved = await dbGet('reports', open.dataset.open);
      const digests = (await Promise.all(saved.digestKeys.map((k) => dbGet('digests', k)))).filter((g) => g && g.moves > 0);
      if (!digests.length) throw new Error('Os dados dessa análise não estão mais salvos. Rode a análise de novo.');
      current = { saved, digests, report: buildReport(digests) };
      tab = 'losses';
      renderReport();
    } catch (err) {
      showError(err.message);
    }
  });

  // ---------------- relatório ----------------
  const persist = () => dbPut('reports', current.saved.id, current.saved).catch((err) => console.warn('Progresso não salvo:', err));

  function renderReport() {
    const { saved, report: r } = current;
    $('pfSetup').hidden = true;
    $('pfReport').hidden = false;
    const stat = (v, l) => `<div class="pf-stat"><b>${v}</b><span>${l}</span></div>`;
    $('pfHead').innerHTML = `
      <div class="pf-head-row">
        <div><h2>${escapeHtml(saved.username)} <span class="muted small">· ${SITE[saved.platform]} · ${classNames(saved.classes)}</span></h2>
        <p class="muted small">${fmtDate(r.from)} a ${fmtDate(r.to)}${saved.failed ? ` · ${saved.failed} partida(s) não puderam ser lidas` : ''}</p></div>
        <div class="pf-head-actions"><button type="button" class="ghost small" id="pfNew">Nova análise</button>
        <button type="button" class="ghost small" id="pfDelete" title="Apaga este relatório, o plano de 30 dias e o progresso dos puzzles">Apagar análise</button></div>
      </div>
      <div class="pf-stats">${stat(r.games, r.games === 1 ? 'partida' : 'partidas')}${stat(r.wins, r.wins === 1 ? 'vitória' : 'vitórias')}${stat(r.losses, r.losses === 1 ? 'derrota' : 'derrotas')}${stat(r.draws, r.draws === 1 ? 'empate' : 'empates')}${stat(r.accuracy == null ? '—' : r.accuracy.toFixed(1), 'precisão média')}</div>`;
    $('pfNew').onclick = showSetup;
    $('pfDelete').onclick = async (e) => {
      if (!confirmed(e.target)) return;
      try {
        await removeReport(saved.id);
        showError('');
      } catch (err) {
        showError('Não foi possível apagar a análise: ' + err.message);
      }
      showSetup();
    };
    renderTab();
    window.scrollTo(0, 0);
  }

  function showSetup() {
    $('pfReport').hidden = true;
    $('pfSetup').hidden = false;
    renderSaved();
  }

  $('pfTabs').addEventListener('click', (e) => {
    const b = e.target.closest('button');
    if (!b) return;
    tab = b.dataset.tab;
    renderTab();
  });

  function renderTab() {
    $('pfTabs').querySelectorAll('button').forEach((b) => b.classList.toggle('active', b.dataset.tab === tab));
    $('pfPuzzle').hidden = tab !== 'puzzles' || !current.saved.puzzles.length;
    $('pfBody').hidden = !$('pfPuzzle').hidden;
    if (tab === 'puzzles') return renderPuzzles();
    $('pfBody').innerHTML = { losses: lossesHtml, errors: errorsHtml, style: styleHtml, plan: planHtml }[tab]();
    $('pfBody').querySelectorAll('[data-fen]').forEach((el) =>
      new Board(el).render(el.dataset.fen, {
        flipped: el.dataset.flip === '1',
        arrows: [
          { from: el.dataset.bad.slice(0, 2), to: el.dataset.bad.slice(2, 4), color: '#ca3431' },
          { from: el.dataset.best.slice(0, 2), to: el.dataset.best.slice(2, 4), color: '#4f9a2f' },
        ],
      }));
  }

  // Lista de partidas clicáveis; ply = lance em que a análise abre
  const gameLink = (g, ply, text) =>
    `<button type="button" class="moment" data-game="${escapeHtml(g.url)}" data-ply="${ply}"><span><b>vs ${escapeHtml(g.opponent)}</b> <small class="muted">${TIME_CLASS[g.timeClass] || ''} · ${fmtDate(g.endTime)}</small><br>${text}</span></button>`;
  const errorText = (e) => `${moveNo(e)} ${escapeHtml(e.san)} (melhor: ${escapeHtml(e.bestSan || '?')}) · chance de vitória de ${e.wBefore.toFixed(0)}% para ${e.wAfter.toFixed(0)}%`;
  const LIST_MAX = 12;
  const linkList = (items) => `<div class="moments">${items.slice(0, LIST_MAX).join('')}</div>${items.length > LIST_MAX ? `<p class="muted small">Mostrando ${LIST_MAX} de ${items.length}.</p>` : ''}`;
  // Barra com rótulo e valor que abre a lista de partidas
  const barRow = (label, n, max, note, inner) => `
    <details class="pf-bar"><summary><span class="pf-bar-label">${label}</span><span class="pf-bar-n">${n}</span>
      <span class="pf-track"><span style="width:${max ? (100 * n) / max : 0}%"></span></span>${note ? `<span class="pf-bar-note muted">${note}</span>` : ''}</summary>${inner}</details>`;

  function lossesHtml() {
    const L = current.report.lossReport;
    const t = current.report.time;
    if (!L.total) return `<div class="headline">${L.headline}</div>`;
    const share = (n) => `${Math.round((100 * n) / L.total)}% das derrotas`;
    const max = Math.max(...L.causes.map((c) => c.games.length));
    const phaseMax = Math.max(1, ...Object.values(L.byPhase));
    const lastText = (g) => {
      const d = g.errors.find((e) => e.decisive);
      return d ? `Decidiu: ${errorText(d)}` : `Posição final: ${g.finalWin.toFixed(0)}% de chance de vitória`;
    };
    const target = (g) => g.errors.find((e) => e.decisive)?.ply + 1 || Infinity;
    return `
      <div class="headline">${L.headline}</div>
      <h3>Por que você perdeu</h3>
      <p class="muted small">Cada derrota conta em uma causa só. Clique para ver as partidas. "Posição ganha" é 75% ou mais de chance de vitória segundo o Stockfish.</p>
      ${L.causes.map((c) => barRow(c.label, c.games.length, max, share(c.games.length), linkList(c.games.map((g) => gameLink(g, target(g), lastText(g)))))).join('')}
      <h3>Como as derrotas terminaram</h3>
      <p>${L.endings.map((e) => `<b>${e.n}</b> ${e.label}`).join(' · ')}</p>
      ${L.hadWon ? `<p>Em <b>${L.hadWon}</b> das ${L.total} derrotas você teve posição ganha em algum momento.</p>` : ''}
      ${L.decided ? `<h3>Em que fase veio o erro decisivo</h3>
        <div class="phase-bars pf-narrow">${Object.entries(L.byPhase).map(([k, n]) => `<div class="phase"><span>${PHASES[k]}</span><div class="bar"><div class="pf-fill" style="width:${(100 * n) / phaseMax}%"></div></div><span class="v">${n}</span></div>`).join('')}</div>
        <p class="muted small">Erro decisivo é o último erro grave cometido quando a partida ainda estava em jogo. ${L.decided} de ${L.total} derrotas têm um.</p>` : ''}
      ${t && t.errors ? `<h3>O relógio nos seus erros</h3><ul class="pf-notes">
        ${t.lowRate != null && t.okRate != null ? `<li>Com pouco tempo você erra feio em <b>${t.lowRate.toFixed(1)}%</b> dos lances, contra <b>${t.okRate.toFixed(1)}%</b> com tempo normal.</li>` : ''}
        <li><b>${t.low}</b> de ${t.errors} erros graves foram com o relógio no fim.</li>
        ${t.rushed ? `<li><b>${t.rushed}</b> foram lances apressados: jogados rápido demais, com tempo sobrando.</li>` : ''}</ul>` : ''}`;
  }

  function errorsHtml() {
    const { themes, repeated, moves } = current.report;
    if (!themes.length) return '<div class="headline">Nenhum erro grave nesse período.</div>';
    const top = themes.find((t) => !t.broad && t.decisive) || themes[0]; // prefere um tipo de erro concreto
    const byCount = [...themes].sort((a, b) => b.count - a.count || b.decisive - a.decisive);
    const max = byCount[0].count;
    const ex = (list) => linkList(list.map(({ g, e }) => gameLink(g, e.ply + 1, errorText(e))));
    return `
      <div class="headline">O erro que mais custa partidas: ${top.label.toLowerCase()}, ${top.decisive === 1 ? 'que decidiu 1 derrota' : `que decidiu ${top.decisive} derrotas`}.</div>
      <h3>Tipos de erro, do mais frequente ao menos frequente</h3>
      <p class="muted small">O número é a quantidade de erros graves (10 pontos ou mais de chance de vitória perdidos). "Outros erros" são os que não perdem material nem levam a mate direto.</p>
      ${byCount.map((t) => barRow(t.label, t.count, max, `${t.decisive === 1 ? 'decidiu 1 derrota' : `decidiu ${t.decisive} derrotas`} · em ${t.games} ${t.games === 1 ? 'partida' : 'partidas'}`, `<p class="pf-tip">${t.tip}</p>${ex(t.examples)}`)).join('')}
      <h3>O mesmo erro na mesma posição</h3>
      ${repeated.length ? `<p class="muted small">Vermelho é o lance que você repete; verde é o melhor.</p><div class="pf-boards">${repeated
        .map((p) => `<div class="pf-pos"><div class="board" data-fen="${p.fen}" data-flip="${p.color === 'b' ? 1 : 0}" data-bad="${p.uci}" data-best="${p.bestUci}"></div>
          <p><b>${moveNo(p)} ${escapeHtml(p.san)}</b> em ${p.count} partidas, ${p.losses} ${p.losses === 1 ? 'derrota' : 'derrotas'}. O melhor é <b>${escapeHtml(p.bestSan || '?')}</b>.</p>
          <p class="muted small">${escapeHtml(p.opening)}</p></div>`).join('')}</div>`
        : '<p class="muted">Você não repetiu nenhum erro exatamente na mesma posição.</p>'}
      ${moves.length ? `<h3>Lances que mais dão errado</h3>
        <p class="muted small">O mesmo lance jogado como erro grave em partidas diferentes.</p>
        ${moves.map((m) => barRow(`${escapeHtml(m.san)} <small class="muted">de ${m.color === 'w' ? 'brancas' : 'pretas'}</small>`, m.games, Math.max(...moves.map((x) => x.games)), `${m.losses} ${m.losses === 1 ? 'derrota' : 'derrotas'}`, ex(m.examples))).join('')}` : ''}`;
  }

  function styleHtml() {
    const s = current.report.style;
    const pos = (z) => Math.max(3, Math.min(97, 50 + z * 18));
    const table = (list) => list.length
      ? `<table class="pf-table"><tr><th>Abertura</th><th>Partidas</th><th>Pontos</th></tr>${list.map((o) => `<tr><td>${escapeHtml(o.name)}</td><td>${o.games}</td><td>${o.score}%</td></tr>`).join('')}</table>`
      : '<p class="muted">Poucas partidas para comparar.</p>';
    const phases = current.report.phases.filter((p) => p.accuracy != null);
    return `
      <div class="headline">${s.name}</div>
      ${s.axes.length ? `<div class="pf-axes">${s.axes.map((a) => `<div class="pf-axis"><span>${a.left}</span><span class="pf-scale"><i style="left:${pos(a.z)}%"></i></span><span>${a.right}</span></div>`).join('')}</div>
        <p class="muted small">O traço no meio é a média de jogadores do Lichess no mesmo ritmo.</p>` : '<p class="muted">São necessárias pelo menos 5 partidas com 12 lances ou mais para medir o estilo.</p>'}
      <ul class="pf-notes">${s.notes.map((n) => `<li>${n}</li>`).join('')}</ul>
      <div class="pf-stats">
        ${s.conversion != null ? `<div class="pf-stat"><b>${s.conversion}%</b><span>das ${s.ahead} partidas com vantagem decisiva viraram vitória</span></div>` : ''}
        ${s.resilience != null ? `<div class="pf-stat"><b>${s.resilience}%</b><span>das ${s.behind} posições quase perdidas foram salvas</span></div>` : ''}
        <div class="pf-stat"><b>${s.white.score}%</b><span>dos pontos de brancas (${s.white.games} partidas)</span></div>
        <div class="pf-stat"><b>${s.black.score}%</b><span>dos pontos de pretas (${s.black.games} partidas)</span></div>
      </div>
      ${phases.length ? `<h3>Precisão por fase</h3><div class="phase-bars pf-narrow">${phases.map((p) => `<div class="phase"><span>${PHASES[p.key]}</span><div class="bar"><div class="pf-fill" style="width:${p.accuracy}%"></div></div><span class="v">${p.accuracy.toFixed(0)}%</span></div>`).join('')}</div>` : ''}
      <h3>Aberturas</h3>
      <p class="muted small">Pontos: vitória vale 1 e empate vale meio.</p>
      <div class="pf-two"><div><h4>De brancas</h4>${table(s.openings.w)}</div><div><h4>De pretas</h4>${table(s.openings.b)}</div></div>`;
  }

  function planHtml() {
    const { plan, progress: pr, puzzles } = current.saved;
    const total = plan.reduce((n, w) => n + w.days.length, 0);
    const done = Object.keys(pr.days).length;
    const num = (id) => puzzles.findIndex((p) => p.id === id) + 1;
    // abre a semana do primeiro dia pendente
    const nextWeek = plan.find((w) => w.days.some((d) => !pr.days[d.n]));
    return `
      <div class="headline">${done} de ${total} dias concluídos</div>
      <p class="muted small">Cerca de 30 a 45 minutos por dia. As três primeiras semanas atacam o que mais custou partidas para você, nessa ordem. Uma nova análise nos mesmos ritmos gera um plano novo.</p>
      ${plan.map((w) => `<details class="pf-week"${w === nextWeek ? ' open' : ''}><summary><b>${w.title}</b><span class="muted small">${w.why}</span></summary>
        <p class="pf-tip"><b>Hábito:</b> ${w.habit}</p>
        ${w.days.map((d) => `<div class="pf-day${pr.days[d.n] ? ' done' : ''}"><label><input type="checkbox" data-day="${d.n}"${pr.days[d.n] ? ' checked' : ''}> <b>Dia ${d.n}</b></label>
          <ul>${d.tasks.map((t) => `<li>${t}</li>`).join('')}</ul>
          ${d.puzzle && num(d.puzzle) ? `<button type="button" class="ghost small" data-puzzle="${num(d.puzzle) - 1}">Puzzle ${num(d.puzzle)}${pr.puzzles[d.puzzle] === 'ok' ? ' (resolvido)' : ''}</button>` : ''}</div>`).join('')}</details>`).join('')}`;
  }

  $('pfBody').addEventListener('click', (e) => {
    const g = e.target.closest('[data-game]');
    if (g) return openFrom(g.dataset.game, Number(g.dataset.ply));
    const p = e.target.closest('[data-puzzle]');
    if (p) {
      tab = 'puzzles';
      puzzle = { index: Number(p.dataset.puzzle) };
      renderTab();
    }
  });
  $('pfBody').addEventListener('change', (e) => {
    const n = e.target.dataset.day;
    if (!n) return;
    const days = current.saved.progress.days;
    if (e.target.checked) days[n] = Date.now();
    else delete days[n];
    e.target.closest('.pf-day').classList.toggle('done', e.target.checked);
    $('pfBody').querySelector('.headline').textContent = `${Object.keys(days).length} de ${current.saved.plan.reduce((a, w) => a + w.days.length, 0)} dias concluídos`;
    persist();
  });

  function openFrom(url, ply) {
    const g = current.digests.find((x) => x.url === url);
    if (g) openGame(g.raw, current.saved.username, ply, g.evals ? { evals: g.evals, info: `${g.engine}, na análise de perfil` } : null);
  }

  // ---------------- puzzles ----------------
  function renderPuzzles() {
    const { puzzles, progress: pr } = current.saved;
    if (!puzzles.length) {
      $('pfBody').innerHTML = '<div class="headline">Não achei erros com resposta clara para montar puzzles. Analise mais partidas.</div>';
      return;
    }
    if (!puzzle || !puzzles[puzzle.index]) {
      const next = puzzles.findIndex((p) => pr.puzzles[p.id] !== 'ok');
      puzzle = { index: next < 0 ? 0 : next };
    }
    puzzle.state ||= 'play';
    drawPuzzle();
  }

  function pickPuzzle(i) {
    puzzle = { index: i, state: 'play' };
    drawPuzzle();
  }

  function drawPuzzle(fenAfter = null, last = null, animate = false) {
    const { puzzles, progress: pr } = current.saved;
    const p = puzzles[puzzle.index];
    if (!board) {
      board = new Board($('pfBoard'));
      board.legalTargets = legalTargets;
      board.onMove = onPuzzleMove;
    }
    const solved = puzzle.state !== 'play';
    const best = p.accepted[0];
    board.render(fenAfter || p.fen, {
      flipped: p.color === 'b',
      lastMove: last,
      animMs: animate ? animMs() : 0,
      marks: { arrows: [], circles: [] },
      arrows: puzzle.state === 'shown' ? [{ from: best.slice(0, 2), to: best.slice(2, 4), color: '#4f9a2f' }] : [],
    });
    const ok = puzzles.filter((x) => pr.puzzles[x.id] === 'ok').length;
    const feedback = {
      play: puzzle.wrong
        ? `<div class="pf-feedback bad">${puzzle.wrong.uci === p.playedUci ? `${escapeHtml(puzzle.wrong.san)} foi o que você jogou na partida${p.refutation ? `, e a resposta é ${escapeHtml(p.refutation)}` : ''}.` : `${escapeHtml(puzzle.wrong.san)} não é o melhor.`} Tente de novo.</div>`
        : '',
      right: `<div class="pf-feedback good">Certo! ${escapeHtml(puzzle.san || '')}</div>`,
      shown: `<div class="pf-feedback">O melhor era ${escapeHtml(p.bestSan)}.</div>`,
    }[puzzle.state];
    $('pfPuzzleSide').innerHTML = `
      <p class="muted small">${ok} de ${puzzles.length} resolvidos${puzzles.length < PUZZLES ? `. Só ${puzzles.length} dos seus erros têm resposta clara o bastante para virar puzzle.` : ''}</p>
      <div class="pf-grid">${puzzles.map((x, i) => `<button type="button" data-i="${i}" class="${pr.puzzles[x.id] || ''}${i === puzzle.index ? ' active' : ''}" title="${{ ok: 'Resolvido', fail: 'Errou ou viu a solução' }[pr.puzzles[x.id]] || 'Ainda não tentou'}">${i + 1}</button>`).join('')}</div>
      <h3>Puzzle ${puzzle.index + 1}: ${p.color === 'w' ? 'brancas' : 'pretas'} jogam</h3>
      <p>Lance ${p.moveNumber} contra ${escapeHtml(p.opponent)}, ${fmtDate(p.endTime)}. Você errou aqui. Qual é o melhor lance?</p>
      ${feedback}
      ${solved ? `<p><b>Tema:</b> ${THEMES[p.theme].label}</p><p><b>Linha:</b> ${escapeHtml(p.line.join(' '))}</p>
        <p class="muted">Na partida você jogou ${escapeHtml(p.playedSan)}${p.refutation ? `, que permite ${escapeHtml(p.refutation)}` : ''}, e perdeu ${p.loss.toFixed(0)} pontos de chance de vitória.</p>
        <p class="pf-tip">${THEMES[p.theme].tip}</p>` : ''}
      <div class="pf-actions">
        ${solved ? `<button type="button" class="primary" data-act="next">Próximo</button><button type="button" class="ghost" data-act="again">Refazer</button><button type="button" class="ghost" data-act="game">Ver na partida</button>`
          : '<button type="button" class="ghost" data-act="show">Mostrar solução</button>'}
      </div>`;
  }

  function legalTargets(sq) {
    if (!current || !puzzle || puzzle.state !== 'play') return null;
    const chess = new Chess(current.saved.puzzles[puzzle.index].fen);
    const piece = chess.get(sq);
    if (!piece || piece.color !== chess.turn()) return null;
    return [...new Set(chess.moves({ square: sq, verbose: true }).map((m) => m.to))];
  }

  // Só a primeira tentativa vale: quem errou antes de acertar fica marcado para revisar
  function mark(p, result) {
    const map = current.saved.progress.puzzles;
    if (result === 'ok' && puzzle.failed) return;
    if (result === 'fail') puzzle.failed = true;
    map[p.id] = result;
    persist();
  }

  async function onPuzzleMove(from, to) {
    const me = puzzle;
    const p = current.saved.puzzles[me.index];
    const chess = new Chess(p.fen);
    let promotion;
    if (chess.moves({ verbose: true }).some((m) => m.from === from && m.to === to && m.promotion)) {
      promotion = await board.askPromotion(to, p.color);
      if (puzzle !== me || me.state !== 'play') return;
      if (!promotion) return drawPuzzle();
    }
    const m = chess.move({ from, to, promotion });
    const uci = from + to + (promotion || '');
    // qualquer mate também resolve
    if (p.accepted.includes(uci) || chess.isCheckmate()) {
      puzzle.state = 'right';
      puzzle.san = m.san;
      puzzle.wrong = null;
      mark(p, 'ok');
      return drawPuzzle(m.after, m, true);
    }
    puzzle.wrong = { uci, san: m.san };
    mark(p, 'fail');
    drawPuzzle();
  }

  $('pfPuzzleSide').addEventListener('click', (e) => {
    const i = e.target.closest('[data-i]');
    if (i) return pickPuzzle(Number(i.dataset.i));
    const act = e.target.closest('[data-act]')?.dataset.act;
    const { puzzles } = current?.saved || {};
    if (act === 'next') pickPuzzle((puzzle.index + 1) % puzzles.length);
    else if (act === 'again') pickPuzzle(puzzle.index);
    else if (act === 'game') openFrom(puzzles[puzzle.index].url, puzzles[puzzle.index].ply);
    else if (act === 'show') {
      mark(puzzles[puzzle.index], 'fail');
      puzzle.state = 'shown';
      drawPuzzle();
    }
  });

  // ---------------- entrada na aba ----------------
  setPlatform(store.get('lastPlatform') === 'lichess' ? 'lichess' : 'chesscom');
  $('pfUser').value = store.get('lastUser:' + platform) || '';
  renderSaved();

  return {
    // player: jogador carregado na aba Partidas, usado para preencher o formulário
    open(player) {
      if (job || current || user || !player) return;
      setPlatform(player.platform);
      $('pfUser').value = player.username;
    },
  };
}
