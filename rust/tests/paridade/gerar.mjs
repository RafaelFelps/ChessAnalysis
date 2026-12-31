// Gera esperado.json: o que o app atual (JavaScript) calcula para as partidas de partidas.json, junto com
// as respostas do motor que ele recebeu. O teste em Rust repete as mesmas respostas e compara as saídas.
// Uso, na raiz do repositório e depois de "npm ci": STOCKFISH=/caminho/do/stockfish node rust/tests/paridade/gerar.mjs
// partidas.json vem da base pública do Lichess (junho de 2019, CC0) com os nicks trocados, mais três partidas históricas.
import { spawn } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { createInterface } from 'node:readline';

const here = new URL('.', import.meta.url);
const root = new URL('../../../', here);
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

const DEPTH = 12;
const PV = 12; // o app nunca lê mais que isso
const child = spawn(process.env.STOCKFISH, { stdio: ['pipe', 'pipe', 'inherit'] });
const output = createInterface({ input: child.stdout })[Symbol.asyncIterator]();
const send = (cmd) => child.stdin.write(cmd + '\n');
send('setoption name MultiPV value 2');

const motor = {};
async function analyse(fen, depth) {
  if (motor[fen]) return motor[fen];
  send(`position fen ${fen}\ngo depth ${depth}`);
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
  await analyzeGame(game, { analyse }, DEPTH);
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
child.kill();
writeFileSync(new URL('esperado.json', here), JSON.stringify({ depth: DEPTH, motor, partidas }));
const classes = {};
for (const p of partidas.flatMap((g) => g.plies)) classes[p.cls] = (classes[p.cls] || 0) + 1;
console.log(classes);
