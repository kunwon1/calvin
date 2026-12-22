"""Calvin's own score against Stockfish's, by Stockfish's score and the kind of position."""
import collections, json, statistics
import chess

def kind(fen):
    b = chess.Board(fen)
    q = len(b.pieces(chess.QUEEN, True)) + len(b.pieces(chess.QUEEN, False))
    heavy = sum(len(b.pieces(t, c)) for t in (chess.QUEEN, chess.ROOK, chess.BISHOP, chess.KNIGHT) for c in (True, False))
    if heavy <= 4 or (q == 0 and heavy <= 6):
        return "endgame"
    return "queens on" if q else "queens off"

rows = [json.loads(l) for l in open("moves-cloud.jsonl", encoding="utf-8")]
rows = [r for r in rows if not r.get("end") and r["calvin"] and not r["lichess"] and abs(r["after"]) < 3000 and abs(r["calvin"]["score"]) < 3000]
buckets = [(-3000,-300),(-300,-150),(-150,-50),(-50,50),(50,150),(150,300),(300,500),(500,1000),(1000,3000)]
print("Calvin's median score (its units) for each band of Stockfish's score, after Calvin's move")
print(f"{'Stockfish':>14}  " + "  ".join(f"{k:>12}" for k in ("queens on","queens off","endgame")))
for lo,hi in buckets:
    line=f"{lo:>6}..{hi:<6}  "
    for k in ("queens on","queens off","endgame"):
        v=[r["calvin"]["score"] for r in rows if lo<=r["after"]<hi and kind(r["fen"])==k]
        line+=f"{(f'{statistics.median(v):+.0f} ({len(v)})' if len(v)>=30 else '-'):>12}  "
    print(line)
