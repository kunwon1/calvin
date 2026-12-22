"""Summarise Stockfish's verdicts on Calvin's moves. Usage: summarise.py moves.jsonl"""

import collections
import json
import math
import statistics
import sys

import chess

MATE = 10000
OPP = {"lynx-0.13.0": 1630, "lynx-0.16.0": 1972, "lynx-0.19.0": 2343, "lynx-1.3.0": 2652,
       "blunder-5.0.0": 2016, "blunder-7.1.0": 2387, "blunder-8.0.0": 2653}


def chances(cp):
    """Winning chances from -1 to 1, as Lichess computes them."""
    cp = max(-MATE, min(MATE, cp))
    return 2 / (1 + math.exp(-0.00368208 * cp)) - 1


def kind(loss):
    if loss >= 0.3:
        return "blunder"
    if loss >= 0.2:
        return "mistake"
    if loss >= 0.1:
        return "inaccuracy"
    return "ok"


def phase(r):
    board = chess.Board(r["fen"])
    heavy = sum(len(board.pieces(t, c)) for t in (chess.QUEEN, chess.ROOK, chess.BISHOP, chess.KNIGHT) for c in (True, False))
    queens = len(board.pieces(chess.QUEEN, True)) + len(board.pieces(chess.QUEEN, False))
    if heavy <= 4 or (queens == 0 and heavy <= 6):
        return "endgame"
    if r["ply"] < 30:
        return "opening"
    return "middlegame"


def passed(board, colour):
    n = 0
    for sq in board.pieces(chess.PAWN, colour):
        f, rk = chess.square_file(sq), chess.square_rank(sq)
        ahead = range(rk + 1, 8) if colour == chess.WHITE else range(0, rk)
        blocked = any(board.piece_at(chess.square(ff, r)) == chess.Piece(chess.PAWN, not colour)
                      for ff in (f - 1, f, f + 1) if 0 <= ff < 8 for r in ahead)
        if not blocked:
            n += 1
    return n


def main():
    rows, games = [], {}
    for line in open(sys.argv[1], encoding="utf-8"):
        r = json.loads(line)
        if r.get("end"):
            continue
        r["loss"] = max(0.0, chances(r["before"]) - chances(r["after"]))
        r["cploss"] = max(0, min(r["before"], 1000) - min(r["after"], 1000)) if abs(r["before"]) < MATE / 2 else 0
        r["kind"] = kind(r["loss"])
        r["phase"] = phase(r)
        # A pair of match games shares a round number; Calvin's colour tells them apart.
        r["game"] = f'{r["game"]}/{r["colour"]}'
        rows.append(r)
        games.setdefault(r["game"], []).append(r)

    print(f"{len(games)} games, {len(rows)} Calvin moves analysed (after the opening book)")
    c = collections.Counter(r["kind"] for r in rows)
    per = {k: c[k] / len(games) for k in ("blunder", "mistake", "inaccuracy")}
    print("per game: " + ", ".join(f"{k} {v:.2f}" for k, v in per.items()))
    print("average centipawn loss:", round(statistics.mean(r["cploss"] for r in rows), 1))

    print("\n== by phase (moves, blunders per 100 moves, mistakes per 100, ACPL)")
    for ph in ("opening", "middlegame", "endgame"):
        rs = [r for r in rows if r["phase"] == ph]
        if rs:
            print(f"{ph:11} {len(rs):6} {100*sum(r['kind']=='blunder' for r in rs)/len(rs):5.2f} "
                  f"{100*sum(r['kind']=='mistake' for r in rs)/len(rs):5.2f} {statistics.mean(r['cploss'] for r in rs):6.1f}")

    print("\n== by opponent (games, score, blunders per game, ACPL)")
    for opp in sorted({r["opp"] for r in rows}, key=lambda o: OPP.get(o, 0)):
        gs = [g for g in games.values() if g[0]["opp"] == opp]
        rs = [r for g in gs for r in g]
        if not gs[0][0]["lichess"]:
            print(f"{opp:15} {len(gs):4} {100*statistics.mean(g[0]['score'] for g in gs):5.1f}% "
                  f"{sum(r['kind']=='blunder' for r in rs)/len(gs):5.2f} {statistics.mean(r['cploss'] for r in rs):6.1f}")
    lich = [g for g in games.values() if g[0]["lichess"]]
    rs = [r for g in lich for r in g]
    print(f"{'Lichess':15} {len(lich):4} {100*statistics.mean(g[0]['score'] for g in lich if g[0]['score'] is not None):5.1f}% "
          f"{sum(r['kind']=='blunder' for r in rs)/len(lich):5.2f} {statistics.mean(r['cploss'] for r in rs):6.1f}")

    print("\n== by colour (blunders per game, ACPL)")
    for col in "wb":
        gs = [g for g in games.values() if g[0]["colour"] == col]
        rs = [r for g in gs for r in g]
        print(col, len(gs), round(sum(r['kind'] == 'blunder' for r in rs) / len(gs), 2), round(statistics.mean(r['cploss'] for r in rs), 1))

    print("\n== by clock, match games only (moves, blunders per 100 moves, ACPL)")
    for lo, hi in ((0, 10), (10, 30), (30, 60), (60, 1e9)):
        rs = [r for r in rows if not r["lichess"] and r["clock"] is not None and lo <= r["clock"] < hi]
        if rs:
            print(f"{lo:>3}-{hi if hi < 1e9 else '':<4}s {len(rs):6} {100*sum(r['kind']=='blunder' for r in rs)/len(rs):5.2f} {statistics.mean(r['cploss'] for r in rs):6.1f}")

    print("\n== by Calvin's search depth (moves, blunders per 100 moves)")
    for lo, hi in ((0, 7), (7, 9), (9, 11), (11, 14), (14, 99)):
        rs = [r for r in rows if r["calvin"] and lo <= r["calvin"]["depth"] < hi]
        if rs:
            print(f"depth {lo}-{hi-1}: {len(rs):6} {100*sum(r['kind']=='blunder' for r in rs)/len(rs):5.2f}")

    # Lost and thrown-away games.
    print("\n== results against what the position promised")
    thrown, saved, lost_from_level = [], [], []
    for gid, g in games.items():
        best = max(r["before"] for r in g)
        worst = min(r["before"] for r in g)
        if g[0]["score"] is None:
            continue
        if best >= 300 and g[0]["score"] < 1:
            thrown.append((gid, best, g[0]["score"]))
        if worst <= -300 and g[0]["score"] > 0:
            saved.append(gid)
        if g[0]["score"] == 0 and best >= 100:
            lost_from_level.append(gid)
    print(f"games where Calvin was +3 or better and did not win: {len(thrown)} "
          f"(drawn {sum(1 for t in thrown if t[2] == 0.5)}, lost {sum(1 for t in thrown if t[2] == 0)})")
    print(f"games where Calvin was -3 or worse and did not lose: {len(saved)}")
    print(f"lost games: {sum(1 for g in games.values() if g[0]['score'] == 0)}, of which Calvin was a pawn or more ahead at some point: {len(lost_from_level)}")

    # Where Calvin's own score disagrees with Stockfish's after its move.
    print("\n== Calvin's own score against Stockfish's, after Calvin's move (match games, |scores| < 1000)")
    pairs = [r for r in rows if r["calvin"] and abs(r["calvin"]["score"]) < 1000 and abs(r["after"]) < 1000]
    over = [r["calvin"]["score"] - r["after"] for r in pairs]
    print(f"{len(pairs)} moves; Calvin minus Stockfish: mean {statistics.mean(over):+.0f}, median {statistics.median(over):+.0f}")
    for ph in ("opening", "middlegame", "endgame"):
        d = [r["calvin"]["score"] - r["after"] for r in pairs if r["phase"] == ph]
        if d:
            print(f"  {ph:11} mean {statistics.mean(d):+5.0f}  mean size {statistics.mean(abs(x) for x in d):5.0f}")
    # Passed pawns: does Calvin over- or under-value them?
    buckets = collections.defaultdict(list)
    for r in pairs:
        b = chess.Board(r["fen"])
        me = chess.WHITE if r["colour"] == "w" else chess.BLACK
        diff = passed(b, me) - passed(b, not me)
        key = "more passed pawns" if diff > 0 else "fewer passed pawns" if diff < 0 else "equal passed pawns"
        buckets[key].append(r["calvin"]["score"] - r["after"])
    for k, d in buckets.items():
        print(f"  {k:19} {len(d):6} moves, Calvin minus Stockfish mean {statistics.mean(d):+5.0f}")

    # Blunders: did Calvin see them coming?
    bl = [r for r in rows if r["kind"] == "blunder"]
    seen = [r for r in bl if r["calvin"]]
    unseen = [r for r in seen if r["calvin"]["score"] - r["after"] >= 150]
    print(f"\n== blunders: {len(bl)}; with Calvin's own score: {len(seen)}; "
          f"Calvin thought its move was at least 1.5 pawns better than it was: {len(unseen)}")
    print("by phase:", collections.Counter(r["phase"] for r in bl))
    with open("blunders.jsonl", "w", encoding="utf-8") as f:
        for r in bl:
            f.write(json.dumps(r) + "\n")


if __name__ == "__main__":
    main()
