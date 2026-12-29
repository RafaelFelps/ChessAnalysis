// Estilo de jogo: mede hábitos em cada partida e compara com jogadores do mesmo ritmo

// Média e desvio entre jogadores (cerca de 250 por ritmo), por ritmo.
// Calculado sobre partidas ranqueadas da base pública do Lichess (database.lichess.org, CC0).
export const BASELINE = {
  bullet: { checks: [6.7, 2.1], advance: [30.5, 5.9], captures: [25, 2.2], queenTrade: [37.5, 7.8], castled: [48.5, 22.6], oppCastle: [15.4, 5.8], timeUse: [47.3, 12.1] },
  blitz: { checks: [7.2, 2], advance: [30.9, 5.4], captures: [24.2, 2.1], queenTrade: [36.1, 7.3], castled: [46.7, 19.6], oppCastle: [14.5, 8], timeUse: [37.5, 10.4] },
  rapid: { checks: [7.8, 1.8], advance: [32.4, 4.5], captures: [24.8, 2], queenTrade: [38, 9.1], castled: [44.3, 21.4], oppCastle: [14.3, 6], timeUse: [29.9, 11.1] },
  classical: { checks: [8.9, 2.7], advance: [35.6, 6.4], captures: [25.5, 2.8], queenTrade: [41.3, 8.5], castled: [34.4, 19.3], oppCastle: [13.6, 6], timeUse: [9, 10.3] },
};

// Hábitos medidos numa partida (null = não se aplica, ex.: partida curta demais)
export function styleOf(plies, color, { baseTime, timeClass } = {}) {
  const mine = plies.filter((p) => p.color === color);
  const out = { checks: null, advance: null, captures: null, queenTrade: null, castled: null, oppCastle: null, timeUse: null };
  if (mine.length < 12) return out;
  const n = mine.length;
  out.checks = (100 * mine.filter((p) => /[+#]/.test(p.san)).length) / n;
  out.captures = (100 * mine.filter((p) => p.captured).length) / n;

  // peças (não peões nem rei) levadas à metade adversária fora do final
  const pieceMoves = mine.filter((p) => p.moveNumber <= 30 && 'nbrq'.includes(p.piece));
  if (pieceMoves.length >= 5) {
    const rank = (p) => (color === 'w' ? Number(p.to[1]) : 9 - Number(p.to[1]));
    out.advance = (100 * pieceMoves.filter((p) => rank(p) >= 5).length) / pieceMoves.length;
  }

  // damas fora do tabuleiro até o lance 25 (só em partidas que chegaram lá)
  if (mine[n - 1].moveNumber >= 25) {
    let queens = 2;
    for (const p of plies) {
      if (p.moveNumber > 25) break;
      if (p.captured === 'q') queens--;
      if (p.promotion === 'q') queens++;
    }
    out.queenTrade = queens === 0 ? 100 : 0;
  }

  const castle = (c) => plies.find((p) => p.color === c && p.san.startsWith('O-O'));
  const my = castle(color);
  const opp = castle(color === 'w' ? 'b' : 'w');
  const side = (p) => (p.san.startsWith('O-O-O') ? 'q' : 'k');
  out.castled = my && my.moveNumber <= 10 ? 100 : 0;
  out.oppCastle = my && opp && side(my) !== side(opp) ? 100 : 0;

  // quanto do tempo inicial já tinha gasto no lance 20
  const at20 = mine.find((p) => p.moveNumber === 20);
  if (at20 && at20.clock != null && baseTime && timeClass !== 'daily')
    out.timeUse = 100 * Math.max(0, Math.min(1, 1 - at20.clock / baseTime));
  return out;
}

const mean = (a) => a.reduce((s, x) => s + x, 0) / a.length;

// Junta os hábitos de várias partidas: média do jogador, média de referência e distância em desvios (z)
export function styleProfile(games) {
  const res = {};
  for (const key of ['checks', 'advance', 'captures', 'queenTrade', 'castled', 'oppCastle', 'timeUse']) {
    const used = games.filter((g) => g.style && g.style[key] != null);
    if (used.length < 5) continue;
    const refs = used.map((g) => (BASELINE[g.timeClass] || BASELINE.classical)[key]);
    const value = mean(used.map((g) => g.style[key]));
    const ref = mean(refs.map((r) => r[0]));
    res[key] = { value, ref, z: (value - ref) / mean(refs.map((r) => r[1])), games: used.length };
  }
  return res;
}
