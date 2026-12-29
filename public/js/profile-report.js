// Relatório da aba Perfil: junta os resumos das partidas em causas de derrota, erros repetidos, estilo e plano de treino
import { WON, posKey } from './profile-analysis.js';
import { styleProfile } from './profile-style.js';

// broad: erros sem um motivo tático claro, agrupados pela fase da partida
export const THEMES = {
  allowMate: { label: 'Permitir mate forçado', tip: 'Antes de jogar, confira todos os xeques que o adversário tem.' },
  missMate: { label: 'Não ver um mate a seu favor', tip: 'Com o rei adversário exposto, calcule todos os xeques até o fim.' },
  hangs: { label: 'Deixar peça desprotegida', tip: 'Antes de soltar a peça, veja o que o seu lance deixou de defender.' },
  badSquare: { label: 'Colocar a peça onde ela é capturada', tip: 'Confira quem ataca a casa de destino antes de jogar.' },
  badCapture: { label: 'Capturas que perdem material', tip: 'Conte atacantes e defensores, e calcule a recaptura antes de tomar.' },
  missTactic: { label: 'Não ver um ganho de material', tip: 'A cada lance do adversário, liste xeques, capturas e ameaças disponíveis para você.' },
  allowTactic: { label: 'Permitir uma tática do adversário', tip: 'Procure garfos, cravadas e ataques duplos contra você antes de confirmar o lance.' },
  pawn: { label: 'Entregar um peão', tip: 'Confira se todos os seus peões continuam defendidos depois do lance.' },
  king: { label: 'Enfraquecer o próprio rei', tip: 'Evite mover os peões na frente do rei sem um motivo concreto.' },
  opening: { label: 'Outros erros de abertura', broad: true, tip: 'Revise as linhas que você mais joga e as posições em que já errou.' },
  plan: { label: 'Outros erros de meio-jogo', broad: true, tip: 'Sem tática na posição, melhore a sua pior peça.' },
  endgame: { label: 'Outros erros de final', broad: true, tip: 'Ative o rei e estude os finais básicos de peões e torres.' },
};

const sum = (a, f) => a.reduce((s, x) => s + f(x), 0);
const pct = (n, d) => (d ? Math.round((100 * n) / d) : 0);
const plural = (n, one, many) => `${n} ${n === 1 ? one : many}`;

export function buildReport(digests) {
  const losses = digests.filter((g) => g.outcome === 'loss');
  const wins = digests.filter((g) => g.outcome === 'win');
  const withAcc = digests.filter((g) => g.accuracy != null);
  const report = {
    games: digests.length,
    wins: wins.length,
    losses: losses.length,
    draws: digests.length - wins.length - losses.length,
    accuracy: withAcc.length ? sum(withAcc, (g) => g.accuracy) / withAcc.length : null,
    from: Math.min(...digests.map((g) => g.endTime)),
    to: Math.max(...digests.map((g) => g.endTime)),
    lossReport: lossReport(losses),
    themes: themeReport(digests),
    repeated: repeatedPositions(digests),
    moves: repeatedMoves(digests),
    time: timeReport(digests),
    phases: phaseReport(digests),
    style: styleReport(digests),
  };
  report.focuses = focuses(report);
  return report;
}

// ---------- derrotas ----------
// Cada derrota entra em uma única causa, então a soma fecha com o total
const CAUSES = [
  ['timeWon', 'No tempo, com posição ganha', (g) => g.reason === 'time' && g.finalWin >= WON],
  ['timeEven', 'No tempo, com jogo em aberto', (g) => g.reason === 'time' && g.finalWin >= 25],
  ['timeLost', 'No tempo, já em posição perdida', (g) => g.reason === 'time'],
  ['abandon', 'Abandono (saiu ou ficou sem jogar)', (g) => g.reason === 'abandon'],
  ['resignOpen', 'Desistiu com jogo em aberto', (g) => g.reason === 'resign' && g.finalWin >= 40],
  ['thrown', 'Tinha posição ganha e errou', (g) => g.peakWin >= WON],
  ['openingLoss', 'Ficou perdido na abertura', (g) => decisiveOf(g)?.phase === 'opening'],
  ['blunder', 'Um erro grave decidiu um jogo equilibrado', (g) => (decisiveOf(g)?.loss ?? 0) >= 20],
  ['outplayed', 'Foi superado aos poucos', () => true],
];
const ENDINGS = { time: 'no tempo', mate: 'por xeque-mate', resign: 'por desistência', abandon: 'por abandono', other: 'de outra forma' };

const decisiveOf = (g) => g.errors.find((e) => e.decisive);

function lossReport(losses) {
  const buckets = CAUSES.map(([key, label]) => ({ key, label, games: [] }));
  for (const g of losses) buckets[CAUSES.findIndex(([, , test]) => test(g))].games.push(g);
  const endings = {};
  for (const g of losses) endings[g.reason] = (endings[g.reason] || 0) + 1;

  const n = losses.length;
  const onTime = endings.time || 0;
  const timeWon = buckets[0].games.length;
  const had = losses.filter((g) => g.peakWin >= WON);
  let headline;
  if (!n) headline = 'Nenhuma derrota nesse período.';
  else if (onTime && onTime / n >= 0.2)
    headline = `${onTime} das ${n} derrotas ${onTime === 1 ? 'foi' : 'foram'} no tempo${timeWon ? `, e em ${timeWon} delas você estava com a posição ganha` : ''}.`;
  else if (had.length / n >= 0.3) headline = `Em ${had.length} das ${n} derrotas você chegou a ter a posição ganha.`;
  else {
    const top = [...buckets].sort((a, b) => b.games.length - a.games.length)[0];
    headline = `A causa mais comum: ${top.label.toLowerCase()} (${top.games.length} de ${n} derrotas).`;
  }

  const byPhase = { opening: 0, middlegame: 0, endgame: 0 };
  let decided = 0;
  for (const g of losses) {
    const d = decisiveOf(g);
    if (d) {
      byPhase[d.phase]++;
      decided++;
    }
  }
  return {
    headline,
    total: n,
    causes: buckets.filter((b) => b.games.length).sort((a, b) => b.games.length - a.games.length),
    endings: Object.entries(endings).sort((a, b) => b[1] - a[1]).map(([k, v]) => ({ key: k, label: ENDINGS[k], n: v })),
    onTime, timeWon,
    hadWon: had.length,
    byPhase, decided,
  };
}

// ---------- erros repetidos ----------
const grave = (g) => g.errors.filter((e) => e.loss >= 10);

function themeReport(digests) {
  const map = {};
  for (const g of digests) {
    for (const e of grave(g)) {
      const t = (map[e.theme] ||= { key: e.theme, count: 0, games: new Set(), decisive: 0, loss: 0, examples: [] });
      t.count++;
      t.games.add(g.url);
      t.loss += e.loss;
      if (e.decisive) t.decisive++;
      t.examples.push({ g, e });
    }
  }
  return Object.values(map)
    .map((t) => ({
      ...t,
      ...THEMES[t.key],
      games: t.games.size,
      avgLoss: t.loss / t.count,
      examples: t.examples.sort((a, b) => (b.e.decisive ? 100 : 0) + b.e.loss - (a.e.decisive ? 100 : 0) - a.e.loss),
    }))
    .sort((a, b) => b.decisive - a.decisive || b.loss - a.loss);
}

// O mesmo lance ruim jogado na mesma posição em partidas diferentes
function repeatedPositions(digests) {
  const map = new Map();
  for (const g of digests) {
    for (const e of g.errors) {
      const key = posKey(e.fen) + e.uci;
      if (!map.has(key)) map.set(key, []);
      map.get(key).push({ g, e });
    }
  }
  return [...map.values()]
    .map((all) => [...new Map(all.map((x) => [x.g.url, x])).values()]) // conta cada partida uma vez
    .filter((l) => l.length >= 2)
    .map((list) => ({
      ...list[0].e,
      opening: list[0].g.opening,
      count: list.length,
      losses: list.filter((x) => x.g.outcome === 'loss').length,
      examples: list,
    }))
    .sort((a, b) => b.count * b.loss + b.losses * 10 - (a.count * a.loss + a.losses * 10))
    .slice(0, 6);
}

// O mesmo lance (ex.: "Bg5") como erro grave em posições diferentes
function repeatedMoves(digests) {
  const map = {};
  for (const g of digests) {
    for (const e of grave(g)) {
      const san = e.san.replace(/[+#]/g, '');
      const m = (map[e.color + san] ||= { san, color: e.color, piece: e.piece, list: [] });
      m.list.push({ g, e });
    }
  }
  return Object.values(map)
    .map((m) => ({
      ...m,
      games: new Set(m.list.map((x) => x.g.url)).size,
      losses: new Set(m.list.filter((x) => x.g.outcome === 'loss').map((x) => x.g.url)).size,
      examples: m.list,
    }))
    .filter((m) => m.games >= 3)
    .sort((a, b) => b.losses - a.losses || b.games - a.games)
    .slice(0, 6);
}

// ---------- tempo e fases ----------
function timeReport(digests) {
  const timed = digests.filter((g) => g.time.moves);
  if (!timed.length) return null;
  const s = (k) => sum(timed, (g) => g.time[k]);
  const lowMoves = s('lowMoves');
  const okMoves = s('moves') - lowMoves;
  const all = timed.flatMap(grave);
  return {
    lowShare: pct(lowMoves, lowMoves + okMoves),
    lowRate: lowMoves >= 30 ? (100 * s('lowErrors')) / lowMoves : null,
    okRate: okMoves >= 30 ? (100 * (s('errors') - s('lowErrors'))) / okMoves : null,
    errors: all.length,
    rushed: all.filter((e) => e.rushed).length,
    low: all.filter((e) => e.low).length,
  };
}

function phaseReport(digests) {
  return ['opening', 'middlegame', 'endgame'].map((key) => {
    const list = digests.map((g) => g.phases[key]).filter(([acc, n]) => acc != null && n >= 4);
    const n = sum(list, (x) => x[1]);
    return { key, accuracy: n ? sum(list, (x) => x[0] * x[1]) / n : null, games: list.length };
  });
}

// ---------- estilo ----------
function family(name) {
  const base = name.split(':')[0].trim();
  const m = base.match(/^(.*?\b(?:Defense|Game|Opening|Gambit|Attack|System)\b)/);
  return (m ? m[1] : base) || 'Sem nome';
}

const score = (list) => pct(sum(list, (g) => (g.outcome === 'win' ? 1 : g.outcome === 'draw' ? 0.5 : 0)), list.length);

function styleReport(digests) {
  const habits = styleProfile(digests);
  const z = (k) => habits[k]?.z ?? 0;
  // ataque: xeques e peças no campo adversário; simplificação: trocas e damas fora cedo
  const attack = (z('checks') + z('advance') + 0.5 * z('oppCastle')) / 2.5;
  const simplify = (z('captures') + z('queenTrade')) / 2;
  const fast = -z('timeUse');
  const axes = [
    { key: 'attack', left: 'Posicional', right: 'Atacante', z: attack, known: !!habits.checks },
    { key: 'simplify', left: 'Mantém a tensão', right: 'Simplifica', z: simplify, known: !!habits.captures },
    { key: 'fast', left: 'Pensa bastante', right: 'Joga rápido', z: fast, known: !!habits.timeUse },
    { key: 'king', left: 'Adia o roque', right: 'Roca cedo', z: z('castled'), known: !!habits.castled },
  ].filter((a) => a.known);

  const LIMIT = 0.5;
  let name = 'Equilibrado';
  if (Math.max(Math.abs(attack), Math.abs(simplify)) >= LIMIT)
    name = Math.abs(attack) >= Math.abs(simplify)
      ? attack > 0 ? 'Atacante' : 'Posicional'
      : simplify > 0 ? 'Simplificador' : 'Jogador de tensão';
  const pace = fast >= LIMIT ? 'que joga rápido' : fast <= -LIMIT ? 'que pensa bastante' : '';

  const cmp = (k) => (z(k) >= LIMIT ? 'mais que a média' : z(k) <= -LIMIT ? 'menos que a média' : 'como a média');
  const v = (k) => habits[k].value.toFixed(0);
  const notes = [];
  if (habits.advance) notes.push(`${v('advance')}% dos lances de peça vão para o campo adversário, ${cmp('advance')} (${habits.advance.ref.toFixed(0)}%).`);
  if (habits.checks) notes.push(`Dá xeque em ${habits.checks.value.toFixed(1)}% dos lances, ${cmp('checks')} (${habits.checks.ref.toFixed(1)}%).`);
  if (habits.queenTrade) notes.push(`Em ${v('queenTrade')}% das partidas longas as damas saem até o lance 25, ${cmp('queenTrade')} (${habits.queenTrade.ref.toFixed(0)}%).`);
  if (habits.castled) notes.push(`Roca até o lance 10 em ${v('castled')}% das partidas, ${cmp('castled')} (${habits.castled.ref.toFixed(0)}%).`);
  if (habits.timeUse) notes.push(`No lance 20 já gastou ${v('timeUse')}% do tempo, ${cmp('timeUse')} (${habits.timeUse.ref.toFixed(0)}%).`);

  const ahead = digests.filter((g) => g.peakWin >= 85);
  const behind = digests.filter((g) => g.lowWin <= 15);
  const openings = {};
  for (const color of ['w', 'b']) {
    const map = {};
    for (const g of digests) if (g.color === color && g.opening) (map[family(g.opening)] ||= []).push(g);
    openings[color] = Object.entries(map)
      .filter(([, l]) => l.length >= 2)
      .map(([n, l]) => ({ name: n, games: l.length, score: score(l) }))
      .sort((a, b) => b.games - a.games)
      .slice(0, 6);
  }
  const side = (c) => digests.filter((g) => g.color === c);
  return {
    name: [name, pace].filter(Boolean).join(' '),
    axes, notes, openings,
    ahead: ahead.length,
    conversion: ahead.length ? pct(ahead.filter((g) => g.outcome === 'win').length, ahead.length) : null,
    behind: behind.length,
    resilience: behind.length ? pct(behind.filter((g) => g.outcome !== 'loss').length, behind.length) : null,
    white: { games: side('w').length, score: score(side('w')) },
    black: { games: side('b').length, score: score(side('b')) },
  };
}

// ---------- plano de 30 dias ----------
// Focos de treino. themes: temas de erro que o foco ataca (também escolhem os puzzles da semana)
const FOCUS = {
  safety: {
    title: 'Parar de entregar material', themes: ['hangs', 'badSquare', 'badCapture', 'allowTactic', 'pawn'],
    drills: [
      'Resolva 15 problemas de "peça indefesa". Só vale acertar de primeira.',
      'Abra 2 derrotas recentes e anote, em cada lance seu, qual peça ficou sem defesa.',
      'Resolva 15 problemas de garfo e ataque duplo, sempre olhando também a defesa.',
      'Resolva 15 problemas de cravada e raio X.',
      'Reveja 3 capturas suas que perderam material (aba Erros repetidos) e conte atacantes e defensores.',
      'Resolva 20 problemas mistos sem limite de tempo, com meta de 85% de acerto.',
    ],
    habit: 'Antes de cada lance, pergunte: o que ele pode capturar agora?',
  },
  tactics: {
    title: 'Enxergar as suas chances', themes: ['missTactic', 'missMate'],
    drills: [
      'Resolva 20 problemas de ganho de material em 2 lances.',
      'Resolva 20 problemas de mate em 2.',
      'Reveja 3 chances perdidas (aba Erros repetidos) e escreva qual era o sinal na posição.',
      'Resolva 15 problemas de desvio e eliminação da defesa.',
      'Resolva 10 problemas de mate em 3, calculando tudo antes de mover.',
      'Faça 10 minutos de problemas cronometrados e anote os temas que errou.',
    ],
    habit: 'A cada lance do adversário, liste xeques, capturas e ameaças a seu favor.',
  },
  king: {
    title: 'Proteger o rei', themes: ['allowMate', 'king'],
    drills: [
      'Resolva 20 problemas de mate em 1 e 2 e identifique o padrão de cada um.',
      'Reveja 3 partidas em que levou mate e ache o lance em que o rei ficou exposto.',
      'Estude os padrões de mate mais comuns: corredor, sufocado e beijo da dama.',
      'Resolva 15 problemas de defesa: achar o único lance que segura.',
      'Reveja 2 partidas e marque cada peão que você moveu na frente do rei.',
      'Resolva 15 problemas de ataque ao roque para reconhecer o perigo pelo outro lado.',
    ],
    habit: 'Antes de mover um peão na frente do rei, procure outro lance útil.',
  },
  clock: {
    title: 'Controlar o relógio', themes: [],
    drills: [
      'Defina metas de relógio: no lance 10, ao menos 85% do tempo; no lance 20, ao menos 60%.',
      'Abra 2 derrotas no tempo e veja, na aba Lances, os 3 lances em que mais gastou.',
      'Treine finais simples com 1 minuto no relógio: dama e rei, torre e rei.',
      'Resolva 20 problemas fáceis com no máximo 20 segundos cada.',
      'Repasse os 8 primeiros lances das suas aberturas até jogá-los sem pensar.',
      'Jogue 2 partidas com incremento e termine as duas com tempo sobrando.',
    ],
    habit: 'Gaste tempo só quando a posição mudar: troca, ataque ou ameaça direta.',
  },
  convert: {
    title: 'Ganhar as partidas ganhas', themes: [],
    drills: [
      'Abra 2 partidas em que perdeu uma posição ganha e ache o lance da virada.',
      'Jogue contra o computador uma posição com peça a mais e vença 2 vezes.',
      'Estude quando trocar peças: em vantagem troque peças, não peões.',
      'Jogue contra o computador uma posição com 2 peões a mais e vença 2 vezes.',
      'Resolva 15 problemas de defesa: em vantagem, o que importa é evitar o contra-ataque.',
      'Reveja uma vitória sua e veja onde daria para ganhar de forma mais simples.',
    ],
    habit: 'Com vantagem, primeiro elimine a ameaça do adversário, depois avance.',
  },
  opening: {
    title: 'Sair bem da abertura', themes: ['opening'],
    drills: [
      'Reveja as posições repetidas da aba Erros repetidos e decore o lance certo de cada uma.',
      'Escolha a sua abertura de brancas mais jogada e estude 8 lances da linha principal.',
      'Escolha a sua defesa mais jogada contra 1. e4 e estude 8 lances da linha principal.',
      'Escolha a sua defesa mais jogada contra 1. d4 e estude 8 lances da linha principal.',
      'Veja uma partida comentada de mestre em cada uma das suas aberturas.',
      'Jogue 3 partidas só com essas aberturas e confira onde saiu da linha.',
    ],
    habit: 'Até o lance 10: centro, peças desenvolvidas e rei em segurança.',
  },
  endgame: {
    title: 'Jogar melhor os finais', themes: ['endgame'],
    drills: [
      'Estude rei e peão contra rei: oposição e regra do quadrado.',
      'Estude a posição de Lucena e vença 3 vezes contra o computador.',
      'Estude a posição de Philidor e empate 3 vezes contra o computador.',
      'Resolva 15 problemas de finais de peões.',
      'Reveja 2 finais que você perdeu e compare com o melhor lance do motor.',
      'Jogue contra o computador um final de torre com um peão a mais.',
    ],
    habit: 'Assim que as damas saírem, coloque o rei em jogo.',
  },
  plan: {
    title: 'Escolher melhores planos', themes: ['plan'],
    drills: [
      'Abra 2 partidas, pare no lance 15 e escreva qual é a pior peça de cada lado.',
      'Estude colunas abertas e casas fracas em uma partida comentada.',
      'Estude estruturas de peões: peão isolado e peões dobrados.',
      'Reveja 3 erros de plano (aba Erros repetidos) e explique por que o lance do motor é melhor.',
      'Assista ou leia uma partida comentada da sua abertura principal até o fim.',
      'Jogue uma partida lenta e anote o seu plano a cada 5 lances.',
    ],
    habit: 'Sem tática na posição, melhore a sua pior peça.',
  },
};

// Ordena os focos pelo número de derrotas que cada um explica
function focuses(r) {
  const themed = (keys) => r.themes.filter((t) => keys.includes(t.key));
  const list = Object.entries(FOCUS).map(([key, f]) => {
    const t = themed(f.themes);
    const count = sum(t, (x) => x.count);
    const decisive = sum(t, (x) => x.decisive);
    let weight = decisive + count / 50;
    let why = `${plural(count, 'erro grave', 'erros graves')} em ${r.games} partidas, ${plural(decisive, 'decidiu uma derrota', 'decidiram derrotas')}.`;
    if (key === 'clock') {
      weight = r.lossReport.onTime;
      why = `${plural(r.lossReport.onTime, 'derrota', 'derrotas')} no tempo em ${r.lossReport.total}.`;
    }
    if (key === 'convert') {
      weight = r.lossReport.hadWon * 0.6; // parte dessas derrotas já conta em outro foco
      why = `Em ${r.lossReport.hadWon} de ${r.lossReport.total} derrotas você chegou a ter a posição ganha.`;
    }
    return { key, title: f.title, themes: f.themes, weight, why };
  });
  return list.sort((a, b) => b.weight - a.weight);
}

// 4 semanas (3 focos + consolidação) e 2 dias de fechamento; cada dia leva um puzzle dos próprios erros
export function buildPlan(focusList, puzzles) {
  const main = focusList.slice(0, 3);
  const pool = [...puzzles];
  const take = (themes) => {
    const i = pool.findIndex((p) => themes.includes(p.theme));
    return pool.splice(i >= 0 ? i : 0, 1)[0]?.id ?? null;
  };
  const weeks = main.map((f, w) => ({
    title: `Semana ${w + 1}: ${FOCUS[f.key].title}`,
    why: f.why,
    habit: FOCUS[f.key].habit,
    days: [
      ...FOCUS[f.key].drills.map((d, i) => ({ tasks: [d, i % 2 ? 'Jogue 1 partida pensando só no hábito da semana.' : 'Jogue 2 partidas pensando só no hábito da semana.'], puzzle: take(f.themes) })),
      { tasks: ['Revisão: refaça os puzzles que errou nesta semana.', 'Analise no app a sua pior partida da semana e anote uma lição.'], puzzle: take(f.themes) },
    ],
  }));
  weeks.push({
    title: 'Semana 4: juntar tudo',
    why: 'Alterna os três focos para fixar os hábitos em partida.',
    habit: 'Use os três hábitos das semanas anteriores em toda partida.',
    days: [
      ...Array.from({ length: 6 }, (_, i) => {
        const f = main[i % 3];
        return { tasks: [`${FOCUS[f.key].title}: ${FOCUS[f.key].drills[i < 3 ? 0 : 3]}`, 'Jogue 2 partidas e analise a pior no app.'], puzzle: take(f.themes) };
      }),
      { tasks: ['Revisão: refaça todos os puzzles que ainda não acertou.', 'Releia as lições anotadas nas 4 semanas.'], puzzle: take([]) },
    ],
  });
  weeks.push({
    title: 'Fechamento: medir a evolução',
    why: 'Compara o seu jogo de agora com o do início do plano.',
    habit: 'Jogue como num torneio: sem pressa e sem distração.',
    days: [
      { tasks: ['Jogue 3 partidas no seu ritmo principal aplicando os três hábitos.'], puzzle: take([]) },
      { tasks: ['Rode a análise de perfil de novo e compare as causas de derrota com as de hoje.'], puzzle: take([]) },
    ],
  });
  let day = 0;
  for (const w of weeks) for (const d of w.days) d.n = ++day;
  return weeks;
}
