// Análise em massa para a aba Perfil: avalia as partidas em paralelo, resume cada uma e monta os puzzles
import { Engine } from './engine.js';
import { parseGame, evaluatePosition, classifyMove, summarize, balance, uciToMove, pvToSan, packEvals } from './analysis.js';
import { outcomeFor, openingName, lossReason } from './sources.js';
import { styleOf } from './profile-style.js';
import { Chess } from '/vendor/chess.js';

// Muda quando o formato ou o critério do resumo muda, para não reaproveitar resumos antigos
const DIGEST_VERSION = 1;
const ENGINE_KIND = 'sf19lite'; // leve: dá para rodar vários ao mesmo tempo
const PUZZLE_DEPTH = 16;

export const WON = 75; // % de chance de vitória a partir da qual a posição conta como ganha

export const digestKey = (raw, username, depth) => [DIGEST_VERSION, depth, username, raw.url].join('|');

// Posição sem os contadores de lances: a mesma posição em partidas diferentes tem a mesma chave
export const posKey = (fen) => fen.split(' ').slice(0, 4).join(' ');

// ---------- vários motores em paralelo ----------
export class EnginePool {
  static async create() {
    const pool = new EnginePool();
    const size = Math.max(1, Math.min(6, (navigator.hardwareConcurrency || 2) - 1));
    pool.engines = [await Engine.start(ENGINE_KIND, 1, 16)]; // se o motor não carregar, falha aqui
    pool.engines.push(...(await Promise.all(Array.from({ length: size - 1 }, () => Engine.start(ENGINE_KIND, 1, 16)))));
    return pool;
  }

  // Aplica fn(engine, item) a todos os itens, um por motor de cada vez
  async map(items, fn) {
    let next = 0;
    await Promise.all(
      this.engines.map(async (engine) => {
        while (next < items.length && !this.closed) await fn(engine, items[next++]);
      })
    );
  }

  setMultiPv(n) {
    for (const e of this.engines) e.send(`setoption name MultiPV value ${n}`);
  }

  close() {
    this.closed = true;
    for (const e of this.engines) e.terminate();
  }
}

// ---------- resumo de uma partida ----------
// cache: avaliações das posições de abertura, que se repetem muito entre partidas
export async function digestGame(engine, raw, username, depth, cache) {
  const game = parseGame(raw.pgn);
  const color = raw.white.username.toLowerCase() === username ? 'w' : 'b';
  const persp = (win) => (color === 'w' ? win : 100 - win);
  const fens = [game.startFen, ...game.plies.map((p) => p.fenAfter)];
  const evals = [];
  for (let i = 0; i < fens.length; i++) {
    const key = i <= 24 ? posKey(fens[i]) : null;
    const ev = (key && cache.get(key)) || (await evaluatePosition(engine, fens[i], depth));
    if (key && !ev.terminal) cache.set(key, ev);
    evals.push(ev);
  }
  game.plies.forEach((p, i) => classifyMove(p, evals[i], evals[i + 1], game.plies[i - 1]));
  game.evals = evals;
  const sum = summarize(game, color);
  const outcome = outcomeFor(raw, username);
  const mine = game.plies.filter((p) => p.color === color);
  const wins = evals.map((e) => persp(e.win));

  const base = game.baseTime;
  const timed = raw.time_class !== 'daily' && base ? mine.filter((p) => p.clock != null && p.timeSpent != null && p.moveNumber > 3) : [];
  const avg = timed.length ? timed.reduce((s, p) => s + p.timeSpent, 0) / timed.length : 0;
  const lowLimit = raw.time_class === 'bullet' ? 10 : Math.max(20, (base || 0) * 0.1);
  const isLow = (p) => timed.includes(p) && p.clock < lowLimit;
  const isRushed = (p) =>
    raw.time_class !== 'bullet' && timed.includes(p) && p.clock >= base * 0.2 && p.timeSpent < Math.max(2, avg * 0.4);

  const errors = mine
    .filter((p) => p.loss >= 5 && p.cls !== 'forced')
    .map((p) => ({
      ply: p.index, moveNumber: p.moveNumber, color, san: p.san, uci: p.uci, fen: p.fenBefore, piece: p.piece, phase: p.phase,
      cls: p.cls, loss: p.loss, wBefore: p.wBefore, wAfter: p.wAfter, theme: themeOf(p, game.plies),
      bestUci: p.bestUci, bestSan: p.bestSan, bestLine: p.bestLine, refutation: p.refutation || null,
      low: isLow(p), rushed: isRushed(p),
    }));

  // lance que decidiu a derrota: o último erro grave cometido quando ainda havia jogo
  const finalWin = wins[wins.length - 1];
  const reason = outcome === 'loss' ? lossReason(raw, username) : null;
  let decisive = null;
  if (outcome === 'loss' && !(reason === 'time' && finalWin >= 40))
    decisive = [...errors].reverse().find((e) => e.loss >= 10 && e.wBefore >= 40) || null;
  if (decisive) decisive.decisive = true;

  const me = color === 'w' ? raw.white : raw.black;
  const opp = color === 'w' ? raw.black : raw.white;
  return {
    url: raw.url,
    raw: {
      platform: raw.platform, url: raw.url, pgn: raw.pgn, time_class: raw.time_class, time_control: raw.time_control, end_time: raw.end_time,
      white: raw.white, black: raw.black, openingName: raw.openingName, eco: raw.eco, termination: raw.termination, accuracies: raw.accuracies,
    },
    timeClass: raw.time_class, endTime: raw.end_time, color, outcome, reason,
    opponent: opp.username, myRating: Number(me.rating) || null, oppRating: Number(opp.rating) || null,
    opening: openingName(raw),
    moves: mine.length,
    accuracy: sum.accuracy,
    phases: Object.fromEntries(Object.entries(sum.phases).map(([k, v]) => [k, [v.accuracy, v.moves]])),
    finalWin, peakWin: Math.max(...wins), lowWin: Math.min(...wins),
    errors,
    evals: packEvals(evals), // para abrir a partida depois sem analisar de novo
    engine: `Stockfish 19 Lite, profundidade ${depth}`,
    time: {
      lowMoves: timed.filter(isLow).length,
      moves: timed.length,
      lowErrors: errors.filter((e) => e.low && e.loss >= 10).length,
      errors: errors.filter((e) => e.loss >= 10 && timed.some((p) => p.index === e.ply)).length,
      left: timed.length ? timed[timed.length - 1].clock / base : null,
    },
    style: styleOf(game.plies, color, { baseTime: base, timeClass: raw.time_class }),
  };
}

// ---------- tema do erro ----------
// Variação de material (em pontos, do ponto de vista do jogador) ao seguir uma linha a partir de fen.
// Mede sempre depois de um lance do adversário, para contar a recaptura dele.
function materialSwing(fen, pv, color, start) {
  const sim = new Chess(fen);
  let swing = balance(sim, color) - start;
  const closing = sim.turn() === color ? 1 : 0; // a linha fecha num lance do adversário
  for (let k = 0; k < Math.min(pv.length, 7); k++) {
    try {
      sim.move(uciToMove(pv[k]));
    } catch {
      break;
    }
    if (k % 2 === closing) swing = balance(sim, color) - start;
  }
  return swing;
}

function weakensKing(p, plies) {
  if (p.phase === 'endgame') return false;
  if (p.piece === 'k' && !p.san.startsWith('O-O')) return true;
  if (p.piece !== 'p') return false;
  const castle = plies.find((x) => x.color === p.color && x.index < p.index && x.san.startsWith('O-O'));
  if (!castle) return false;
  const files = castle.san.startsWith('O-O-O') ? 'abc' : 'fgh';
  return files.includes(p.from[0]);
}

// Cada erro recebe um único tema, do mais concreto para o mais geral
function themeOf(p, plies) {
  if (p.allowedMate) return 'allowMate';
  if (p.missedMate) return 'missMate';
  if (p.hungPiece) {
    if (p.captured) return 'badCapture';
    return p.refutation && p.refutation.includes('x' + p.to) ? 'badSquare' : 'hangs';
  }
  // compara o material no fim da melhor linha com o do fim da linha que o lance permitiu
  const start = balance(new Chess(p.fenBefore), p.color);
  const best = materialSwing(p.fenBefore, p.bestEval.lines[0]?.pv || [], p.color, start);
  const actual = materialSwing(p.fenAfter, p.evalAfter.lines[0]?.pv || [], p.color, start);
  if (best - actual >= 2) return actual <= -2 || best < 2 ? 'allowTactic' : 'missTactic';
  if (weakensKing(p, plies)) return 'king';
  if (best - actual >= 1) return 'pawn';
  return { opening: 'opening', middlegame: 'plan', endgame: 'endgame' }[p.phase];
}

// ---------- puzzles ----------
// Confere os erros com busca mais funda e fica com os que têm resposta clara.
// Um puzzle aceita todo lance praticamente tão bom quanto o melhor.
export async function buildPuzzles(pool, digests, count, onProgress) {
  const seen = new Set();
  const candidates = [];
  for (const g of digests) {
    for (const e of g.errors) {
      const key = posKey(e.fen);
      if (e.loss < 15 || e.wBefore < 45 || !e.bestUci || seen.has(key)) continue;
      seen.add(key);
      const concrete = ['opening', 'plan'].includes(e.theme) ? 0 : 15;
      candidates.push({ g, e, score: Math.min(e.loss, 50) + concrete + (e.decisive ? 25 : 0) });
    }
  }
  candidates.sort((a, b) => b.score - a.score);
  // no máximo 2 por partida na frente da fila; o resto só entra se faltar
  const perGame = new Map();
  const first = [];
  const rest = [];
  for (const c of candidates) {
    const n = perGame.get(c.g.url) || 0;
    perGame.set(c.g.url, n + 1);
    (n < 2 ? first : rest).push(c);
  }
  const queue = [...first, ...rest].slice(0, count * 5);

  pool.setMultiPv(3);
  const good = [];
  let order = 0;
  const jobs = queue.map((c) => ({ ...c, order: order++ }));
  await pool.map(jobs, async (engine, job) => {
    if (good.length >= count) return;
    const { g, e } = job;
    const ev = await evaluatePosition(engine, e.fen, PUZZLE_DEPTH);
    const persp = (w) => (e.color === 'w' ? w : 100 - w);
    const lines = (ev.lines || []).map((l) => ({ uci: l.pv[0], win: persp(l.win), pv: l.pv }));
    if (lines.length < 2 || lines[0].win < 45) return;
    const accepted = lines.filter((l) => lines[0].win - l.win <= 3);
    const played = lines.find((l) => l.uci === e.uci);
    const next = lines.find((l) => !accepted.includes(l));
    // sem resposta clara: muitos lances servem, a alternativa é quase igual ou o erro não se confirmou
    if (!next || accepted.length > 2 || lines[0].win - next.win < 10 || (played && lines[0].win - played.win < 10)) return;
    if (good.length >= count) return;
    good.push({
      id: `${g.url}#${e.ply}`, url: g.url, ply: e.ply, fen: e.fen, color: e.color, theme: e.theme, phase: e.phase,
      accepted: accepted.map((l) => l.uci),
      bestSan: pvToSan(e.fen, [lines[0].uci])[0],
      line: pvToSan(e.fen, lines[0].pv, 7),
      playedUci: e.uci, playedSan: e.san, refutation: e.refutation, loss: e.loss, moveNumber: e.moveNumber,
      opponent: g.opponent, endTime: g.endTime, outcome: g.outcome, timeClass: g.timeClass, order: job.order,
    });
    onProgress(good.length, count);
  });
  pool.setMultiPv(1);
  return good.sort((a, b) => a.order - b.order);
}
