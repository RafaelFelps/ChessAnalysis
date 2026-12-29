// Acesso às partidas do chess.com e do Lichess, no mesmo formato para o resto do app
const DRAW_RESULTS = new Set(['agreed', 'repetition', 'stalemate', 'insufficient', '50move', 'timevsinsufficient']);
export const TIME_CLASS = { bullet: 'Bullet', blitz: 'Blitz', rapid: 'Rápida', classical: 'Clássica', daily: 'Diária' };
export const SITE = { chesscom: 'chess.com', lichess: 'Lichess' };

export async function api(path) {
  const r = await fetch('/api/' + path);
  if (r.status === 404) throw new Error('Usuário não encontrado no chess.com.');
  if (!r.ok) throw new Error(`Erro ${r.status} ao consultar o chess.com.`);
  return r.json();
}

// Lichess: JSON comum ou NDJSON (uma partida por linha) na exportação de partidas
export async function lichessApi(path, ndjson = false) {
  const r = await fetch('/lichess/' + path);
  if (r.status === 404) throw new Error('Usuário não encontrado no Lichess.');
  if (r.status === 429) throw new Error('O Lichess limitou as consultas por um minuto. Tente de novo em instantes.');
  if (!r.ok) throw new Error(`Erro ${r.status} ao consultar o Lichess.`);
  if (!ndjson) return r.json();
  return (await r.text()).split('\n').filter((l) => l.trim()).map((l) => JSON.parse(l));
}

export const LICHESS_SPEED = { ultraBullet: 'bullet', bullet: 'bullet', blitz: 'blitz', rapid: 'rapid', classical: 'classical', correspondence: 'daily' };

// Converte uma partida do Lichess para o mesmo formato das do chess.com usado no resto do app
export function normalizeLichess(g) {
  if (g.variant !== 'standard' || !g.moves || !g.pgn || ['aborted', 'noStart', 'created', 'started'].includes(g.status)) return null;
  const isDraw = !g.winner && ['draw', 'stalemate', 'outoftime', 'insufficientMaterialClaim'].includes(g.status);
  const side = (color) => {
    const p = g.players[color] || {};
    const name = p.user ? p.user.name : p.aiLevel ? `Stockfish nível ${p.aiLevel}` : 'Anônimo';
    return {
      username: name,
      rating: p.rating ?? '?',
      result: g.winner === color ? 'win' : isDraw ? 'agreed' : 'lose',
    };
  };
  const white = side('white');
  const black = side('black');
  const winnerName = g.winner ? (g.winner === 'white' ? white : black).username : null;
  const how = {
    mate: 'checkmate', resign: 'resignation', outoftime: 'on time', timeout: 'abandonment',
    stalemate: 'stalemate', draw: 'agreement', insufficientMaterialClaim: 'insufficient material',
  }[g.status];
  const termination = winnerName
    ? `${winnerName} won${how ? ' by ' + how : ''}`
    : how === 'stalemate' ? 'Game drawn by stalemate' : how === 'insufficient material' ? 'Game drawn by insufficient material' : 'Game drawn';
  const pa = (c) => g.players[c] && g.players[c].analysis && g.players[c].analysis.accuracy;
  const acc = { white: pa('white'), black: pa('black') };
  return {
    platform: 'lichess',
    url: 'https://lichess.org/' + g.id,
    pgn: g.pgn,
    time_class: LICHESS_SPEED[g.speed] || g.speed,
    time_control: g.clock ? `${g.clock.initial}+${g.clock.increment}` : `1/${(g.daysPerTurn || 1) * 86400}`,
    end_time: Math.round((g.lastMoveAt || g.createdAt) / 1000),
    white,
    black,
    openingName: g.opening ? g.opening.name : '',
    termination,
    status: g.status,
    accuracies: acc.white != null || acc.black != null ? acc : null,
  };
}

export function outcomeFor(g, username) {
  const me = g.white.username.toLowerCase() === username ? g.white : g.black;
  if (me.result === 'win') return 'win';
  if (DRAW_RESULTS.has(me.result)) return 'draw';
  return 'loss';
}

export function openingName(g) {
  if (g.openingName != null) return g.openingName;
  const slug = ((g.eco || '').split('/openings/')[1] || '').split('...')[0];
  if (!slug) return '';
  const words = [];
  for (const w of slug.split('-')) {
    if (/^\.*\d/.test(w)) break;
    words.push(w);
  }
  return decodeURIComponent(words.join(' '));
}

export function escapeHtml(s) {
  return String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
}

// Como a partida terminou para quem perdeu: 'time' | 'mate' | 'resign' | 'abandon' | 'other'
export function lossReason(g, username) {
  if (g.platform === 'lichess')
    return { outoftime: 'time', mate: 'mate', resign: 'resign', timeout: 'abandon' }[g.status] || 'other';
  const me = g.white.username.toLowerCase() === username ? g.white : g.black;
  return { timeout: 'time', checkmated: 'mate', resigned: 'resign', abandoned: 'abandon' }[me.result] || 'other';
}
