"""Features of positional blunders against all of Calvin's moves (analysis only)."""
import collections, json, statistics, sys
import chess

def most_advanced_passer(board, colour):
    best = 0
    for sq in board.pieces(chess.PAWN, colour):
        f, rk = chess.square_file(sq), chess.square_rank(sq)
        ahead = range(rk + 1, 8) if colour == chess.WHITE else range(0, rk)
        if not any(board.piece_at(chess.square(ff, r)) == chess.Piece(chess.PAWN, not colour)
                   for ff in (f - 1, f, f + 1) if 0 <= ff < 8 for r in ahead):
            rel = rk if colour == chess.WHITE else 7 - rk
            best = max(best, rel)
    return best  # 0 none, 1..6 = rank 2..7

def feats(r):
    b = chess.Board(r["fen"])
    me = b.turn
    mv = b.parse_san(r["move"])
    piece = b.piece_at(mv.from_square).piece_type
    b.push(mv)
    return {
        "opp_passer": most_advanced_passer(b, not me),
        "my_passer": most_advanced_passer(b, me),
        "piece": chess.piece_name(piece),
        "before_bucket": "winning (>+2)" if r["before"] > 200 else "better (+0.5..+2)" if r["before"] > 50 else "level" if r["before"] >= -50 else "worse",
    }

allm = [json.loads(l) for l in open("moves-cloud.jsonl", encoding="utf-8")]
allm = [r for r in allm if not r.get("end")]
bl = [json.loads(l) for l in open("blunders-classified.jsonl", encoding="utf-8")]
pos = [r for r in bl if r["type"] == "positional or long-term"]
A = [feats(r) for r in allm[::5]]
P = [feats(r) for r in pos]
def share(rows, key, val): return 100 * sum(1 for x in rows if x[key] == val) / len(rows)
print("opponent has a passed pawn on its 5th rank or further, after Calvin's move:")
print(f"  all moves (sample) {100*sum(x['opp_passer']>=4 for x in A)/len(A):.1f}%   positional blunders {100*sum(x['opp_passer']>=4 for x in P)/len(P):.1f}%")
print("Calvin has such a passed pawn:")
print(f"  all moves {100*sum(x['my_passer']>=4 for x in A)/len(A):.1f}%   positional blunders {100*sum(x['my_passer']>=4 for x in P)/len(P):.1f}%")
print("piece moved (all moves / positional blunders):")
for pc in ["pawn","knight","bishop","rook","queen","king"]:
    print(f"  {pc:7} {share(A,'piece',pc):5.1f}%  {share(P,'piece',pc):5.1f}%")
print("position before the blunder:", collections.Counter(x["before_bucket"] for x in P))
print("eval drop of positional blunders, pawns: median", statistics.median((r['before']-r['after'])/100 for r in pos if abs(r['before'])<5000 and abs(r['after'])<5000))
print("positional blunders by phase:", collections.Counter(r["phase"] for r in pos))
