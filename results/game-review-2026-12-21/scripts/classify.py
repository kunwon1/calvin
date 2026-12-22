"""Classify Calvin's blunders by what Stockfish's best reply line does, and say
how drawn games from winning positions ended. Analysis only (decision 45).

Usage: classify.py blunders.jsonl GAMES.pgn...
"""

import collections
import io
import json
import os
import multiprocessing as mp
import re
import sys

import chess
import chess.engine
import chess.pgn

SF = os.environ["CALVIN_SF"]  # the Stockfish 19 program
VALUE = {chess.PAWN: 1, chess.KNIGHT: 3, chess.BISHOP: 3, chess.ROOK: 5, chess.QUEEN: 9, chess.KING: 0}
engine = None


def start():
    global engine
    engine = chess.engine.SimpleEngine.popen_uci(SF)
    engine.configure({"Threads": 1, "Hash": 64})


def material(board, colour):
    return sum(VALUE[p.piece_type] for p in board.piece_map().values() if p.color == colour)


def classify(r):
    board = chess.Board(r["fen"])
    me = board.turn
    board.push_san(r["move"])
    info = engine.analyse(board, chess.engine.Limit(nodes=400000))
    pv = info.get("pv", [])[:10]
    score = info["score"].pov(me)
    balance0 = material(board, me) - material(board, not me)
    b = board.copy()
    first_capture = bool(pv) and b.is_capture(pv[0])
    first_check = bool(pv) and b.gives_check(pv[0])
    promotes = False
    swing_at = None
    for i, mv in enumerate(pv):
        if mv.promotion and b.turn != me:
            promotes = True
        b.push(mv)
        bal = material(b, me) - material(b, not me)
        if swing_at is None and bal <= balance0 - 2:
            swing_at = i
    lost = balance0 - (material(b, me) - material(b, not me))
    if score.is_mate() and score.mate() < 0:
        kind = "allows mate"
    elif promotes:
        kind = "lets a pawn promote"
    elif lost >= 2 and swing_at == 0:
        kind = "leaves material hanging"
    elif lost >= 2:
        kind = "walks into a combination"
    else:
        kind = "positional or long-term"
    blind = r["calvin"] and r["calvin"]["score"] - r["after"] >= 150
    return {**r, "type": kind, "first_check": first_check, "first_capture": first_capture,
            "lost_material": lost, "pv": [m.uci() for m in pv], "calvin_blind": bool(blind)}


def draw_reason(board):
    if board.is_stalemate():
        return "stalemate"
    if board.is_insufficient_material():
        return "insufficient material"
    if board.halfmove_clock >= 100:
        return "fifty-move rule"
    if board.is_repetition(3):
        return "threefold repetition"
    return "other (agreed or adjudicated)"


def main():
    bl = [json.loads(l) for l in open(sys.argv[1], encoding="utf-8")]
    with mp.Pool(4, initializer=start) as pool:
        out = pool.map(classify, bl)
    with open("blunders-classified.jsonl", "w", encoding="utf-8") as f:
        for r in out:
            f.write(json.dumps(r) + "\n")
    print("== blunder types")
    for k, n in collections.Counter(r["type"] for r in out).most_common():
        blind = sum(1 for r in out if r["type"] == k and r["calvin_blind"])
        print(f"{k:26} {n:4}  ({blind} where Calvin thought its move was fine)")
    print("\n== blunder types by phase")
    for ph in ("opening", "middlegame", "endgame"):
        c = collections.Counter(r["type"] for r in out if r["phase"] == ph)
        print(ph, dict(c.most_common()))
    print("\nopponent's punishing reply is a check:", sum(r["first_check"] for r in out),
          " a capture:", sum(r["first_capture"] for r in out))

    # Draws from winning positions: how did they end?
    scored = collections.defaultdict(list)
    for line in open(os.environ.get("CALVIN_MOVES", "moves.jsonl"), encoding="utf-8"):
        r = json.loads(line)
        if not r.get("end"):
            scored[(r["source"], r["game"], r["colour"])].append(r)
    reasons = collections.Counter()
    for path in sys.argv[2:]:
        source = path.replace("\\", "/").split("/")[-1].replace(".pgn", "")
        text = open(path, encoding="utf-8").read()
        for chunk in re.split(r"\n(?=\[Event )", text):
            g = chess.pgn.read_game(io.StringIO(chunk))
            if g is None or g.headers.get("Result") != "1/2-1/2":
                continue
            h = g.headers
            lichess = "lichess.org" in h.get("Site", "")
            if lichess:
                col = "w" if h["White"] == "calvinbot9000" else "b"
                gid = h.get("GameId")
            else:
                col = "w" if h["White"].startswith("calvin") else "b"
                gid = f"{source}#{h.get('Round', '?')}"
            rows = scored.get((source, gid, col), [])
            if rows and max(r["before"] for r in rows) >= 300:
                board = g.end().board()
                reasons[draw_reason(board)] += 1
    print("\n== drawn games where Calvin was +3 or better: how they ended")
    for k, n in reasons.most_common():
        print(f"{k:30} {n}")


if __name__ == "__main__":
    main()
