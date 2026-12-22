"""Claude's own follow-up questions on the game review.

A. How do won games slip away?  B. Does Calvin know when an ending is won?
Uses moves-cloud.jsonl and blunders-classified.jsonl; nothing runs an engine.
"""
import collections
import json
import statistics

import chess

rows = [json.loads(l) for l in open("moves-cloud.jsonl", encoding="utf-8")]
rows = [r for r in rows if not r.get("end")]
games = collections.defaultdict(list)
for r in rows:
    games[(r["source"], r["game"], r["colour"])].append(r)


def signature(fen, me):
    b = chess.Board(fen)
    def side(c):
        s = ""
        for t, ch in ((chess.QUEEN, "Q"), (chess.ROOK, "R"), (chess.BISHOP, "B"), (chess.KNIGHT, "N")):
            s += ch * len(b.pieces(t, c))
        return s + f"+{len(b.pieces(chess.PAWN, c))}p"
    return f"{side(me)} v {side(not me)}"


def kind_of_ending(fen):
    b = chess.Board(fen)
    q = len(b.pieces(chess.QUEEN, True)) + len(b.pieces(chess.QUEEN, False))
    r = len(b.pieces(chess.ROOK, True)) + len(b.pieces(chess.ROOK, False))
    m = sum(len(b.pieces(t, c)) for t in (chess.BISHOP, chess.KNIGHT) for c in (True, False))
    if q + r + m == 0:
        return "pawn ending"
    if q:
        return "queen ending" if r + m == 0 else "queen and others"
    if r and not m:
        return "rook ending"
    if m and not r:
        return "minor-piece ending"
    if r + m <= 4:
        return "rook and minor pieces"
    return "middlegame-like"


# A. Won games that slipped.
print("== A. Games from +3 or better that Calvin did not win")
slipped = []
for key, g in games.items():
    g.sort(key=lambda r: r["ply"])
    if g[0]["score"] is None or g[0]["score"] == 1:
        continue
    peak = max(g, key=lambda r: min(r["before"], 3000))
    if peak["before"] < 300:
        continue
    after_peak = [r for r in g if r["ply"] >= peak["ply"]]
    big = [r for r in after_peak if r["before"] - r["after"] >= 150 and abs(r["before"]) < 5000]
    slipped.append((key, g, peak, after_peak, big))
print(f"{len(slipped)} games")
print("material at the peak (Calvin v opponent), most common:")
for sig, n in collections.Counter(signature(p["fen"], chess.WHITE if p["colour"] == "w" else chess.BLACK) for _, _, p, _, _ in slipped).most_common(10):
    print(f"  {n:3}  {sig}")
print("kind of position at the peak:", dict(collections.Counter(kind_of_ending(p["fen"]) for _, _, p, _, _ in slipped).most_common()))
print("Calvin's own score at the peak (centipawns, its units): median",
      statistics.median(p["calvin"]["score"] for _, _, p, _, _ in slipped if p["calvin"]),
      "; Stockfish's: median", statistics.median(min(p["before"], 3000) for _, _, p, _, _ in slipped))
gone = [len(b) for *_, b in slipped]
print("moves after the peak that each gave back 1.5 pawns or more: mean", round(statistics.mean(gone), 1),
      "; games where a single such move did it:", sum(1 for x in gone if x == 1))
print("moves played from the peak to the end: median", statistics.median(len(a) for *_, a, _ in slipped))

# Draws: Calvin's own score over its last 20 moves.
print("\n== A2. Drawn games from +3: Calvin's own score over its last 20 moves")
for key, g, peak, after, big in slipped:
    if g[0]["score"] != 0.5:
        continue
    last = [r for r in g[-20:] if r["calvin"]]
    if not last:
        continue
    cs = [r["calvin"]["score"] for r in last]
    sf = [min(max(r["before"], -3000), 3000) for r in last]
    print(f"  {key[0][:22]:22} {key[2]}  Calvin mean {statistics.mean(cs):+6.0f}  Stockfish mean {statistics.mean(sf):+6.0f}"
          f"  final material {signature(g[-1]['fen'], chess.WHITE if g[-1]['colour']=='w' else chess.BLACK)}")

# B. Does Calvin know a won ending is won?
print("\n== B. Endings Stockfish scores +3 or better for Calvin: Calvin's own score (its units)")
by = collections.defaultdict(list)
for r in rows:
    if not r["calvin"] or r["lichess"]:
        continue
    k = kind_of_ending(r["fen"])
    if k == "middlegame-like":
        continue
    if 300 <= r["after"] < 5000:
        by[k].append(r["calvin"]["score"])
for k, v in sorted(by.items(), key=lambda kv: -len(kv[1])):
    under = sum(1 for x in v if x < 150)
    print(f"  {k:22} {len(v):6} moves  Calvin median {statistics.median(v):+6.0f}  share where Calvin says under +1.5: {100*under/len(v):4.1f}%")
print("\n  the same for middlegame-like positions:")
v = [r["calvin"]["score"] for r in rows if r["calvin"] and not r["lichess"] and kind_of_ending(r["fen"]) == "middlegame-like" and 300 <= r["after"] < 5000]
print(f"  {'middlegame-like':22} {len(v):6} moves  Calvin median {statistics.median(v):+6.0f}  share under +1.5: {100*sum(1 for x in v if x < 150)/len(v):4.1f}%")
