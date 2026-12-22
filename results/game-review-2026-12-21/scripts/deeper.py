"""Would Calvin avoid its unseen blunders with more search?

Each unseen blunder position is given to Calvin 0.3.0 at two node budgets, the
smaller near what it had in the match, the larger eight times that. Stockfish
then scores any different move Calvin chooses (analysis only, decision 45).
"""
import collections
import json
import multiprocessing as mp
import os
import sys

import chess
import chess.engine

CALVIN = os.environ["CALVIN_ENGINE"]  # Calvin 0.3.0
SF = os.environ["CALVIN_SF"]  # the Stockfish 19 program
SMALL, LARGE = 2_000_000, 16_000_000
calvin = sf = None


def start():
    global calvin, sf
    calvin = chess.engine.SimpleEngine.popen_uci(CALVIN)
    calvin.configure({"Hash": 64})
    sf = chess.engine.SimpleEngine.popen_uci(SF)
    sf.configure({"Threads": 1, "Hash": 64})


def sf_after(board, move, me):
    b = board.copy()
    b.push(move)
    if b.is_game_over():
        out = b.outcome()
        return 0 if out.winner is None else (10000 if out.winner == me else -10000)
    return sf.analyse(b, chess.engine.Limit(nodes=250000))["score"].pov(me).score(mate_score=10000)


def look(r):
    board = chess.Board(r["fen"])
    me = board.turn
    played = board.parse_san(r["move"])
    out = {"fen": r["fen"], "played": r["move"], "phase": r["phase"], "type": r["type"],
           "before": r["before"], "after": r["after"]}
    for name, n in (("small", SMALL), ("large", LARGE)):
        calvin.configure({"Clear Hash": None}) if "Clear Hash" in calvin.options else None
        res = calvin.play(board, chess.engine.Limit(nodes=n), info=chess.engine.INFO_SCORE | chess.engine.INFO_BASIC)
        mv = res.move
        score = res.info.get("score")
        out[name] = {
            "move": board.san(mv), "same": mv == played,
            "depth": res.info.get("depth"),
            "calvin": score.pov(me).score(mate_score=10000) if score else None,
            "sf": r["after"] if mv == played else sf_after(board, mv, me),
        }
    return out


def main():
    bl = [json.loads(l) for l in open("blunders-classified.jsonl", encoding="utf-8")]
    unseen = [r for r in bl if r["calvin_blind"] and not r["lichess"]]
    with mp.Pool(4, initializer=start) as pool:
        res = pool.map(look, unseen)
    with open("deeper.jsonl", "w", encoding="utf-8") as f:
        for r in res:
            f.write(json.dumps(r) + "\n")
    print(f"{len(res)} unseen blunders from match games")
    for name in ("small", "large"):
        same = sum(r[name]["same"] for r in res)
        fixed = sum(1 for r in res if not r[name]["same"] and r[name]["sf"] - r["after"] >= 150)
        print(f"{name} ({SMALL if name == 'small' else LARGE:,} nodes): plays the blunder again {same}; "
              f"plays another move {len(res) - same}, of which Stockfish rates {fixed} at least 1.5 pawns better")
        depths = [r[name]["depth"] for r in res if r[name]["depth"]]
        print(f"   depth reached: median {sorted(depths)[len(depths)//2]}")
    for ph in ("opening", "middlegame", "endgame"):
        rs = [r for r in res if r["phase"] == ph]
        if rs:
            fixed = sum(1 for r in rs if not r["large"]["same"] and r["large"]["sf"] - r["after"] >= 150)
            print(f"   {ph:11} {len(rs):4} blunders; fixed by eight times the search: {fixed} ({100*fixed/len(rs):.0f}%)")


if __name__ == "__main__":
    main()
