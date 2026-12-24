# SPDX-FileCopyrightText: 2026 David Moore
# SPDX-License-Identifier: GPL-3.0-or-later
"""How far Calvin's scores fall short of Stockfish's, by kind of position.

    judge ENGINE NAME IN.jsonl.gz OUT.jsonl.gz   asks an engine about the 26,000 positions
    table FILE.jsonl.gz NAME...                  the table by kind of position
    taught ENGINE FILE.jsonl.gz                  what training teaches, and what the engine says

Needs python-chess. WORKERS sets how many engines run at once. Stockfish's
scores are in the files already; it only judges (decision 45).
"""

import collections
import gzip
import json
import math
import multiprocessing as mp
import os
import random
import statistics as st
import sys

import chess
import chess.engine

LOGIT = 255  # Of kira-net: this many centipawns are one logit.
FADE, SHARE = 0.998, 0.5  # What kira-17 was trained with.
NODES = 10_000
BANDS = (50, 150, 300, 500, 1001)
VALUE = {chess.PAWN: 1, chess.KNIGHT: 3, chess.BISHOP: 3, chess.ROOK: 5, chess.QUEEN: 9}
engine = None


def start(path):
    global engine
    engine = chess.engine.SimpleEngine.popen_uci(path, timeout=60)
    engine.configure({"Hash": 16})


def ask(fen, **limit):
    info = engine.analyse(chess.Board(fen), chess.engine.Limit(**limit), game=object())
    return info["score"].relative.score(mate_score=10000)


def search(row):
    return ask(row["fen"], nodes=NODES)


def glance_and_search(row):
    return ask(row["fen"], depth=1), search(row)


def everyone(path, task, rows):
    with mp.Pool(int(os.environ.get("WORKERS", "1")), initializer=start, initargs=(path,)) as pool:
        return pool.map(task, rows, chunksize=20)


def read(path):
    with gzip.open(path, "rt", encoding="utf-8") as file:
        return [json.loads(line) for line in file]


def count(board, colour, *kinds):
    return sum(len(board.pieces(kind, colour)) for kind in kinds)


def kinds(board, better):
    """The kinds a position is of; `better` is the side Stockfish prefers."""
    queens = [count(board, colour, chess.QUEEN) for colour in chess.COLORS]
    pieces = sum(count(board, c, chess.QUEEN, chess.ROOK, chess.BISHOP, chess.KNIGHT) for c in chess.COLORS)
    if pieces <= 4 or (pieces <= 6 and not any(queens)):
        return ["endgame"]
    if not any(queens):
        return ["no queens"]
    if not all(queens):
        return ["one side has a queen"]
    found = ["both queens"]
    worth = [sum(count(board, colour, kind) * value for kind, value in VALUE.items()) for colour in (better, not better)]
    if worth[0] <= worth[1]:
        found.append("- material level or behind")
    files = sorted(chess.square_file(board.king(colour)) for colour in chess.COLORS)
    if files[0] <= 2 and files[1] >= 5:
        found.append("- kings on opposite wings")
    # Pawns of the worse side one or two ranks before its king, on three files.
    king, ahead = board.king(not better), -1 if better else 1
    near = [(chess.square_file(king) + f, chess.square_rank(king) + r * ahead) for f in (-1, 0, 1) for r in (1, 2)]
    pawn = chess.Piece(chess.PAWN, not better)
    shield = sum(board.piece_at(chess.square(f, r)) == pawn for f, r in near if 0 <= f < 8 and 0 <= r < 8)
    found.append("- worse king exposed" if shield <= 1 else "- worse king sheltered")
    return found


def band(score):
    return next((i for i in range(4) if BANDS[i] <= abs(score) < BANDS[i + 1]), None)


def table(rows, names):
    cells = collections.defaultdict(list)
    for row in rows:
        board, sign = chess.Board(row["fen"]), 1 if row["sf"] > 0 else -1
        for kind in kinds(board, board.turn == (sign > 0)):
            cells[kind, band(row["sf"])].append([abs(row["sf"])] + [sign * row[name] for name in names])
    print(f"{'':28}{'band':>9}{'n':>7}{'SF':>6}" + "".join(f"{name:>8}{'<+1':>5}" for name in names))
    for kind in sorted({kind for kind, _ in cells}, key=lambda k: list(dict.fromkeys(k for k, _ in cells)).index(k)):
        for i in range(4):
            cell = cells[kind, i]
            if len(cell) < 60:
                continue
            columns = list(zip(*cell))
            line = f"{kind:28}{BANDS[i]:>4}-{BANDS[i + 1] // 10 * 10:<4}{len(cell):7}{st.median(columns[0]):6.0f}"
            print(line + "".join(f"{st.median(c):8.0f}{100 * sum(v < 100 for v in c) / len(c):4.0f}%" for c in columns[1:]))


def chances(score):
    return 1 / (1 + math.exp(-max(-9000, min(9000, score)) / LOGIT))


def centipawns(chance):
    return LOGIT * math.log(chance / (1 - chance))


def taught(path, rows):
    rows = [row for row in rows if band(row["sf"]) is not None]
    said = everyone(path, glance_and_search, rows)
    cells = collections.defaultdict(list)
    for row, (glance, searched) in zip(rows, said):
        sign = 1 if row["sf"] > 0 else -1
        result = (row["res"] - 0.5) * sign
        score = chances(sign * row["score"])
        faded = 0.5 + result * FADE ** row["left"]
        cells[row["kind"], band(row["sf"])].append((
            0.5 + result, score, SHARE * score + (1 - SHARE) * faded,
            SHARE * score + (1 - SHARE) * (0.5 + result), 0.25 * score + 0.75 * faded,
            0.25 * score + 0.75 * (0.5 + result),
            chances(sign * glance), chances(sign * searched)))
    names = ("results", "score", "taught", "no fade", "share .25", "both", "glance", "searched")
    print(f"{'':12}{'band':>9}{'n':>5}{'won':>5}" + "".join(f"{name:>10}" for name in names))
    for (kind, i), cell in sorted(cells.items()):
        if len(cell) >= 60:
            columns = list(zip(*cell))
            won = 100 * sum(value == 1 for value in columns[0]) / len(cell)
            print(f"{kind:12}{BANDS[i]:>4}-{BANDS[i + 1] // 10 * 10:<4}{len(cell):5}{won:4.0f}%"
                  + "".join(f"{centipawns(st.mean(c)):10.0f}" for c in columns))


if __name__ == "__main__":
    what, *rest = sys.argv[1:]
    if what == "judge":
        path, name, source, target = rest
        positions = read(source)
        for position, answer in zip(positions, everyone(path, search, positions)):
            position[name] = answer
        with gzip.open(target, "wt", encoding="utf-8") as out:
            out.writelines(json.dumps(position) + "\n" for position in positions)
    elif what == "table":
        table(read(rest[0]), rest[1:])
    elif what == "taught":
        taught(rest[0], read(rest[1]))
