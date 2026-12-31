// Gera esperado.json: o que a versão antiga (JavaScript, branch legacy) calcula para as partidas de partidas.json, junto com
// as respostas do motor que ele recebeu. O teste em Rust repete as mesmas respostas e compara as saídas.
// Uso, com uma cópia da branch legacy depois de "npm ci" nela: LEGACY=/caminho/da/copia STOCKFISH=/caminho/do/stockfish node rust/tests/paridade/gerar.mjs
// partidas.json vem da base pública do Lichess (junho de 2019, CC0) com os nicks trocados, mais três partidas históricas.
import { spawn } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { createInterface } from 'node:readline';
import { pathToFileURL } from 'node:url';

const here = new URL('.', import.meta.url);
const root = pathToFileURL(`${process.env.LEGACY}/`);
registerHooks({
  resolve: (spec, ctx, next) =>
    spec === '/vendor/chess.js'
      ? { url: new URL('node_modules/chess.js/dist/esm/chess.js', root).href, format: 'module', shortCircuit: true }
      : next(spec, ctx),
  // public/js são módulos ES, mas o package.json da raiz diz "commonjs"
  load: (url, ctx, next) => next(url, url.includes('/public/js/') ? { ...ctx, format: 'module' } : ctx),
});
const { parseGame, analyzeGame, estimateRating } = await import(new URL('public/js/analysis.js', root));
const { buildInsights, describeMove } = await import(new URL('public/js/insights.js', root));
const { outcomeFor, openingName } = await import(new URL('public/js/sources.js', root));

const { digestGame, buildPuzzles } = await import(new URL('public/js/profile-analysis.js', root));
const { buildReport, buildPlan } = await import(new URL('public/js/profile-report.js', root));

const DEPTH = 12;
const PV = 12; // o app nunca lê mais que isso
const child = spawn(process.env.STOCKFISH, { stdio: ['pipe', 'pipe', 'inherit'] });
const output = createInterface({ input: child.stdout })[Symbol.asyncIterator]();
const send = (cmd) => child.stdin.write(cmd + '\n');

const motor = {};
const motorPuzzles = {}; // mais fundo e com 3 linhas
async function analyse(fen, depth, motor, multipv) {
  if (motor[fen]) return motor[fen];
  send(`setoption name MultiPV value ${multipv}\nposition fen ${fen}\ngo depth ${depth}`);
  const lines = [];
  for (;;) {
    const { value: l } = await output.next();
    if (l.startsWith('bestmove')) return (motor[fen] = { lines: lines.filter(Boolean), bestmove: l.split(' ')[1] });
    if (!l.includes(' pv ') || /(lower|upper)bound/.test(l)) continue;
    const num = (re) => (l.match(re) ? Number(l.match(re)[1]) : null);
    lines[num(/ multipv (\d+)/) - 1] = { cp: num(/ score cp (-?\d+)/), mate: num(/ score mate (-?\d+)/), pv: l.split(' pv ')[1].split(' ').slice(0, PV) };
  }
}

const partidas = [];
for (const raw of JSON.parse(readFileSync(new URL('partidas.json', here)))) {
  const game = parseGame(raw.pgn);
  game.raw = raw;
  game.timeClass = raw.time_class;
  game.opening = openingName(raw);
  if (raw.termination) game.headers.Termination = raw.termination;
  await analyzeGame(game, { analyse: (fen, depth) => analyse(fen, depth, motor, 2) }, DEPTH);
  const lado = (color, name, elo) => {
    const { moves, ...summary } = game.summary[color];
    const { keyMoments, turningPoint, ...ins } = buildInsights(game, color, outcomeFor(raw, name.toLowerCase()));
    return {
      ...summary,
      rating: estimateRating(game.summary[color], elo),
      outcome: outcomeFor(raw, name.toLowerCase()),
      insights: { ...ins, keyMoments: keyMoments.map((m) => m.ply.index), turningPoint: turningPoint && turningPoint.index },
    };
  };
  partidas.push({
    url: raw.url,
    opening: game.opening,
    baseTime: game.baseTime,
    evals: game.evals,
    plies: game.plies.map(({ bestEval, evalAfter, index, fenBefore, isBest, ...p }) => ({ ...p, isBest, texto: describeMove({ ...p, isBest }) })),
    w: lado('w', raw.white.username, raw.white.rating),
    b: lado('b', raw.black.username, raw.black.rating),
  });
}

// ---------- perfil ----------
// Os dois lados de cada partida entram como se fossem do mesmo jogador, e cópias de algumas fazem erros se repetirem.
const pick = (o, ...keys) => Object.fromEntries(keys.map((k) => [k, o[k] ?? null]));
const raws = JSON.parse(readFileSync(new URL('partidas.json', here)));
for (const r of raws.slice(0, 4)) for (const n of [2, 3]) raws.push({ ...r, url: `${r.url}-${n}` });
const digests = [];
const cache = new Map();
for (const raw of raws)
  for (const name of [raw.white.username, raw.black.username])
    digests.push(await digestGame({ analyse: (fen, depth) => analyse(fen, depth, motor, 2) }, raw, name.toLowerCase(), DEPTH, cache));
const PHASES = ['opening', 'middlegame', 'endgame'];
const erro = (e) => ({ ...pick(e, 'ply', 'moveNumber', 'color', 'san', 'uci', 'fen', 'phase', 'loss', 'wBefore', 'wAfter', 'theme', 'bestUci', 'bestSan', 'refutation', 'low', 'rushed'), decisive: !!e.decisive });
const resumo = (g) => ({
  ...pick(g, 'color', 'outcome', 'reason', 'opponent', 'opening', 'moves', 'accuracy', 'finalWin', 'peakWin', 'lowWin'),
  phases: PHASES.map((k) => g.phases[k]),
  errors: g.errors.map(erro),
  time: pick(g.time, 'moves', 'lowMoves', 'errors', 'lowErrors'),
  style: Object.values(g.style),
});
const r = buildReport(digests);
const exemplos = (list) =>
  list.slice(0, 12).map(({ g, e }) => ({ url: g.url, opponent: g.opponent, time_class: g.timeClass, end_time: g.endTime, final_win: g.finalWin, error: e ? erro(e) : null }));
// O app ordena os exemplos por uma conta que, nos empates, sobra 1e-14 e embaralha as cópias. Aqui o empate mantém a ordem.
const peso = ({ e }) => e.loss + (e.decisive ? 100 : 0);
const porPeso = (list) => [...list].sort((a, b) => digests.indexOf(a.g) - digests.indexOf(b.g) || a.e.ply - b.e.ply).sort((a, b) => peso(b) - peso(a));
const relatorio = {
  ...pick(r, 'games', 'wins', 'losses', 'draws', 'accuracy', 'from', 'to'),
  loss_report: {
    headline: r.lossReport.headline, total: r.lossReport.total, on_time: r.lossReport.onTime, had_won: r.lossReport.hadWon,
    causes: r.lossReport.causes.map((c) => ({ label: c.label, count: c.games.length, examples: exemplos(c.games.map((g) => ({ g, e: g.errors.find((e) => e.decisive) }))) })),
    endings: r.lossReport.endings.map((e) => [e.label, e.n]),
    by_phase: PHASES.map((k) => r.lossReport.byPhase[k]),
  },
  themes: r.themes.map((t) => ({ theme: t.key, texto: [t.label, t.tip], ...pick(t, 'count', 'games', 'decisive', 'loss'), examples: exemplos(porPeso(t.examples)) })),
  repeated: r.repeated.map((p) => ({ error: erro(p), ...pick(p, 'opening', 'count', 'losses') })),
  moves: r.moves.map((m) => ({ ...pick(m, 'san', 'color', 'games', 'losses'), count: m.list.length, examples: exemplos(m.examples) })),
  time: { low_rate: r.time.lowRate, ok_rate: r.time.okRate, ...pick(r.time, 'errors', 'rushed', 'low') },
  phases: r.phases.map((p) => p.accuracy),
  style: {
    ...pick(r.style, 'name', 'notes', 'ahead', 'conversion', 'behind', 'resilience', 'white', 'black'),
    axes: r.style.axes.map((a) => pick(a, 'left', 'right', 'z')), white_openings: r.style.openings.w, black_openings: r.style.openings.b,
  },
};
const um = { setMultiPv() {}, async map(items, fn) { for (const i of items) await fn({ analyse: (fen, depth) => analyse(fen, depth, motorPuzzles, 3) }, i); } };
const puzzles = await buildPuzzles(um, digests, 8, () => {});
const perfil = {
  resumos: digests.map(resumo), relatorio, plano: buildPlan(r.focuses, puzzles),
  puzzles: puzzles.map((p) => pick(p, 'id', 'url', 'ply', 'fen', 'color', 'theme', 'accepted', 'bestSan', 'line', 'playedUci', 'playedSan', 'refutation', 'loss', 'moveNumber', 'opponent', 'endTime')),
};
child.kill();
writeFileSync(new URL('esperado.json', here), JSON.stringify({ depth: DEPTH, motor, motorPuzzles, partidas, perfil }));
const classes = {};
for (const p of partidas.flatMap((g) => g.plies)) classes[p.cls] = (classes[p.cls] || 0) + 1;
console.log(classes);
