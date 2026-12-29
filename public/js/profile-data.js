// Dados da aba Perfil: busca das últimas partidas por ritmo e armazenamento local (IndexedDB)
import { api, lichessApi, normalizeLichess } from './sources.js';

export const CLASS_KEYS = ['bullet', 'blitz', 'rapid', 'classical', 'daily'];

// ---------- jogador ----------
// Quantas partidas o jogador tem em cada ritmo (só os ritmos já jogados)
export async function playerCounts(platform, username) {
  const counts = {};
  if (platform === 'lichess') {
    const user = await lichessApi(`user/${encodeURIComponent(username)}`);
    if (user.disabled) throw new Error('Essa conta do Lichess foi encerrada.');
    const n = (k) => user.perfs?.[k]?.games || 0;
    Object.assign(counts, {
      bullet: n('bullet') + n('ultraBullet'), blitz: n('blitz'), rapid: n('rapid'), classical: n('classical'), daily: n('correspondence'),
    });
  } else {
    const stats = await api(`player/${encodeURIComponent(username)}/stats`);
    for (const k of CLASS_KEYS) {
      const r = stats['chess_' + k]?.record;
      counts[k] = r ? (r.win || 0) + (r.loss || 0) + (r.draw || 0) : 0;
    }
  }
  for (const k of CLASS_KEYS) if (!counts[k]) delete counts[k];
  return counts;
}

// ---------- partidas ----------
// Últimas `max` partidas nos ritmos escolhidos, da mais nova para a mais antiga
export async function fetchLastGames(platform, username, classes, max, onProgress, isCancelled) {
  const fetcher = platform === 'lichess' ? lichessGames : chesscomGames;
  const games = await fetcher(username, new Set(classes), max, onProgress, isCancelled);
  return games.sort((a, b) => b.end_time - a.end_time).slice(0, max);
}

async function chesscomGames(username, classes, max, onProgress, isCancelled) {
  const { archives } = await api(`player/${encodeURIComponent(username)}/games/archives`);
  const out = [];
  for (let i = archives.length - 1; i >= 0 && out.length < max; i--) {
    if (isCancelled()) break;
    const { games } = await api(archives[i].split('/pub/')[1]);
    out.push(...games.filter((g) => g.rules === 'chess' && g.pgn && classes.has(g.time_class)));
    onProgress(Math.min(out.length, max));
  }
  return out;
}

async function lichessGames(username, classes, max, onProgress, isCancelled) {
  const PERF = { bullet: 'ultraBullet,bullet', blitz: 'blitz', rapid: 'rapid', classical: 'classical', daily: 'correspondence' };
  const PAGE = 100;
  const out = [];
  let until = null;
  while (out.length < max && !isCancelled()) {
    const params = new URLSearchParams({
      max: PAGE, pgnInJson: 'true', clocks: 'true', opening: 'true', accuracy: 'true', evals: 'false',
      perfType: [...classes].map((c) => PERF[c]).join(','),
    });
    if (until) params.set('until', until);
    const list = await lichessApi(`games/user/${encodeURIComponent(username)}?${params}`, true);
    out.push(...list.map(normalizeLichess).filter(Boolean));
    onProgress(Math.min(out.length, max));
    if (list.length < PAGE) break;
    until = list[list.length - 1].createdAt - 1;
  }
  return out;
}

// ---------- IndexedDB ----------
// digests: resumo de cada partida no perfil; reports: relatórios salvos; analyses: análises completas de partidas abertas
let dbPromise = null;
function db() {
  dbPromise ||= new Promise((resolve, reject) => {
    const req = indexedDB.open('perfil', 2);
    req.onupgradeneeded = () => {
      for (const name of ['digests', 'reports', 'analyses'])
        if (!req.result.objectStoreNames.contains(name)) req.result.createObjectStore(name);
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
  return dbPromise;
}

async function run(store, mode, fn) {
  const tx = (await db()).transaction(store, mode);
  const req = fn(tx.objectStore(store));
  return new Promise((resolve, reject) => {
    tx.oncomplete = () => resolve(req.result);
    tx.onerror = tx.onabort = () => reject(tx.error);
  });
}

export const dbGet = (store, key) => run(store, 'readonly', (s) => s.get(key));
export const dbPut = (store, key, value) => run(store, 'readwrite', (s) => s.put(value, key));
export const dbDelete = (store, key) => run(store, 'readwrite', (s) => s.delete(key));
export const dbAll = (store) => run(store, 'readonly', (s) => s.getAll());
