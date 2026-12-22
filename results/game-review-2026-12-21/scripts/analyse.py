"""Analyse Calvin's games with Stockfish (decision 45: analysis only).

Usage: python -I analyse.py OUT.jsonl NODES WORKERS PGN...

Every position of every game after the opening book is evaluated once by
Stockfish at a fixed number of nodes; each Calvin move gets the drop in
Stockfish's evaluation that it caused, from Calvin's side. One JSON line per
Calvin move. Calvin's own score, depth and time are kept where the game
records them. Resumable: games already in OUT are skipped.
"""

import io
import json
import multiprocessing as mp
import os
import re
import sys

import chess
import chess.engine
import chess.pgn

SF = os.environ["CALVIN_SF"]  # the Stockfish 19 program
MATE = 10000

engine = None
nodes = 0


def start(n):
    global engine, nodes
    nodes = n
    engine = chess.engine.SimpleEngine.popen_uci(SF)
    engine.configure({"Threads": 1, "Hash": 64})


def white_cp(board):
    """Stockfish's score for White, mates as +-MATE minus distance."""
    if board.is_game_over(claim_draw=False):
        out = board.outcome(claim_draw=False)
        if out.winner is None:
            return 0
        return MATE if out.winner == chess.WHITE else -MATE
    info = engine.analyse(board, chess.engine.Limit(nodes=nodes))
    score = info["score"].white()
    return score.score(mate_score=MATE)


def calvin_note(comment, lichess):
    """Calvin's own score (its side), depth and seconds, if recorded."""
    if lichess:
        return None
    m = re.match(r"\s*([+-]?(?:\d+\.\d+|M\d+|-M\d+))/(\d+) ([\d.]+)s", comment)
    if not m:
        return None
    raw = m.group(1)
    if "M" in raw:
        score = MATE if not raw.startswith("-") else -MATE
    else:
        score = round(float(raw) * 100)
    return {"score": score, "depth": int(m.group(2)), "secs": float(m.group(3))}


def lichess_note(node):
    """Calvin's score from the variation lichess-bot records, as White."""
    for v in node.parent.variations[1:] if node.parent else []:
        m = re.search(r"\[%eval ([#\-0-9.]+),(\d+)\]", " ".join(v.end().comments))
        if m:
            e = m.group(1)
            if e.startswith("#"):
                s = -MATE if e.startswith("#-") else MATE
            else:
                s = round(float(e) * 100)
            return {"white_score": s, "depth": int(m.group(2))}
    return None


def analyse(job):
    source, text = job
    game = chess.pgn.read_game(io.StringIO(text))
    h = game.headers
    lichess = "lichess.org" in h.get("Site", "")
    if lichess:
        me = chess.WHITE if h["White"] == "calvinbot9000" else chess.BLACK
        gid = h.get("GameId", h.get("Site", "")[-8:])
    else:
        me = chess.WHITE if h["White"].startswith("calvin") else chess.BLACK
        gid = f"{source}#{h.get('Round', '?')}"
    opp = h["Black"] if me == chess.WHITE else h["White"]
    score = {"1-0": 1.0, "0-1": 0.0, "1/2-1/2": 0.5}.get(h.get("Result", "*"))
    if score is not None and me == chess.BLACK:
        score = 1 - score
    tc = h.get("TimeControl", "")
    base, inc = (float(tc.split("+")[0]), float(tc.split("+")[1])) if "+" in tc else (None, 0.0)
    # The main line: (board before, move, its node).
    plies = []
    board = game.board()
    for node in game.mainline():
        plies.append((board.copy(), node.move, node))
        board.push(node.move)
    start_ply = 0
    if not lichess:
        while start_ply < len(plies) and " ".join(plies[start_ply][2].comments).strip() == "book":
            start_ply += 1
    # Stockfish's score for White before each ply from start_ply, and at the end.
    evals = [white_cp(b) for b, _, _ in plies[start_ply:]] + [white_cp(board)]
    sign = 1 if me == chess.WHITE else -1
    clock = base
    rows = []
    for i in range(start_ply, len(plies)):
        b, mv, node = plies[i]
        if b.turn != me:
            continue
        note = None
        clk = None
        if lichess:
            ln = lichess_note(node)
            if ln:
                note = {"score": sign * ln["white_score"], "depth": ln["depth"], "secs": None}
            clk = node.clock()
        else:
            note = calvin_note(" ".join(node.comments), False)
            if note and clock is not None:
                clock = clock - note["secs"] + inc
                clk = round(clock, 3)
        rows.append({
            "game": gid, "source": source, "lichess": lichess, "opp": opp,
            "colour": "w" if me == chess.WHITE else "b", "score": score,
            "ply": i, "move": b.san(mv), "fen": b.fen(), "pieces": len(b.piece_map()),
            "before": sign * evals[i - start_ply], "after": sign * evals[i - start_ply + 1],
            "calvin": note, "clock": clk, "tc": tc,
        })
    return gid, rows


def jobs(paths, done):
    for path in paths:
        source = os.path.basename(path).replace(".pgn", "")
        with open(path, encoding="utf-8") as f:
            text = f.read()
        for chunk in re.split(r"\n(?=\[Event )", text):
            if not chunk.strip():
                continue
            g = chess.pgn.read_game(io.StringIO(chunk))
            if g is None:
                continue
            h = g.headers
            gid = h.get("GameId") if "lichess.org" in h.get("Site", "") else f"{source}#{h.get('Round', '?')}"
            if gid in done:
                continue
            yield source, chunk


def main():
    out, n, workers, *paths = sys.argv[1:]
    done = set()
    if os.path.exists(out):
        with open(out, encoding="utf-8") as f:
            for line in f:
                done.add(json.loads(line)["game"])
    todo = list(jobs(paths, done))
    print(f"{len(todo)} games to analyse, {len(done)} done", flush=True)
    with mp.Pool(int(workers), initializer=start, initargs=(int(n),)) as pool, open(out, "a", encoding="utf-8") as f:
        for i, (gid, rows) in enumerate(pool.imap_unordered(analyse, todo), 1):
            for r in rows:
                f.write(json.dumps(r) + "\n")
            f.write(json.dumps({"game": gid, "end": True}) + "\n")
            f.flush()
            if i % 10 == 0:
                print(f"{i}/{len(todo)}", flush=True)


if __name__ == "__main__":
    main()
