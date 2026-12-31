# Sorteia puzzles da base aberta do Lichess (CC0, https://database.lichess.org/#puzzles) por tema e nível.
# Uso: python3 puzzles.py lichess_db_puzzle.csv.zst ../assets/puzzles.csv (precisa do pacote zstandard)
import csv, heapq, io, sys, zlib, zstandard
THEMES = "mateIn1 mateIn2 mateIn3 fork pin skewer hangingPiece deflection capturingDefender discoveredAttack defensiveMove kingsideAttack queensideAttack pawnEndgame rookEndgame short oneMove backRankMate smotheredMate trappedPiece".split()
LEVELS = [(600, 1200), (1200, 1600), (1600, 2100)]
EACH = 150
best = {(t, l): [] for t in THEMES for l in range(3)}
f = io.TextIOWrapper(zstandard.ZstdDecompressor().stream_reader(open(sys.argv[1], 'rb')))
next(f)
for line in f:
    p = line.rstrip('\n').split(',')
    rating = int(p[3])
    if int(p[5]) < 92 or int(p[6]) < 1500 or int(p[4]) > 90: continue
    level = next((i for i, (a, b) in enumerate(LEVELS) if a <= rating < b), None)
    if level is None: continue
    themes = p[7].split()
    order = zlib.crc32(p[0].encode())  # sorteio estável
    for t in themes:
        h = best.get((t, level))
        if h is None: continue
        if t == 'short' and not {'crushing', 'advantage'} & set(themes): continue
        if len(h) < EACH: heapq.heappush(h, (-order, line))
        elif -order > h[0][0]: heapq.heapreplace(h, (-order, line))
rows = {}
for h in best.values():
    for o, line in h: rows[line] = o
print({k: len(v) for k, v in best.items() if len(v) < EACH}, len(rows))
with open(sys.argv[2], 'w') as out:
    for line in sorted(rows, key=rows.get):
        p = line.rstrip('\n').split(',')
        kept = [t for t in p[7].split() if t in THEMES and (t != 'short' or 'crushing' in p[7] or 'advantage' in p[7])]
        out.write(';'.join([p[0], p[1], p[2], p[3], ' '.join(kept)]) + '\n')
