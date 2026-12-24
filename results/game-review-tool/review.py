"""Reviews Calvin's games with Stockfish (decision 45: judging only).

    python -I review.py analyse  MOVES PGN...
    python -I review.py classify MOVES BLUNDERS
    python -I review.py deeper   BLUNDERS DEEPER
    python -I review.py judge    POSITIONS JUDGED
    python -I review.py search   POSITIONS SEARCHED
    python -I review.py report   FOLDER PGN... [--before NUMBERS]

Capitals but FOLDER are JSON files with one object a line. `report` reads
moves, blunders, deeper, judged and searched .jsonl from FOLDER, prints every
measure, and writes numbers.json there; missing files leave their measures
out. The programs are named by CALVIN_SF and CALVIN_ENGINE, the number of
processes by WORKERS. The measures are explained in README.md.
"""

import collections
import io
import json
import math
import multiprocessing as mp
import os
import re
import statistics
import sys

import chess
import chess.engine
import chess.pgn

MATE = 10000
NODES = 250_000  # Stockfish, for each position.
REPLY_NODES = 400_000  # Stockfish, for the reply to a blunder.
SMALL, LARGE = 2_000_000, 16_000_000  # Calvin, looking at a blunder again.
JUDGE_NODES = 10_000  # Calvin, for each saved position.
SEARCH_NODES = 4_000_000  # Calvin, for how much longer each depth takes.
UNSEEN = 150  # Calvin's score this far above Stockfish's: it did not see it.
CCRL = {"lynx-0.13.0": 1630, "lynx-0.16.0": 1972, "blunder-5.0.0": 2016, "lynx-0.19.0": 2343,
        "blunder-7.1.0": 2387, "lynx-1.3.0": 2652, "blunder-8.0.0": 2653,
        "lynx-1.5.0": 2819, "zahak-6.2": 2825, "tcheran-6.0": 2962, "lynx-1.7.0": 3119,
        "zahak-8.0": 3161, "tcheran-7.0": 3234}
# For telling kinds of blunder apart. Nothing like it is in Calvin.
VALUE = {chess.PAWN: 1, chess.KNIGHT: 3, chess.BISHOP: 3, chess.ROOK: 5, chess.QUEEN: 9, chess.KING: 0}
PHASES = ("opening", "middlegame", "endgame")

stockfish = calvin = None


def start(which):
    """Starts the programs a worker needs."""
    global stockfish, calvin
    if "s" in which:
        stockfish = chess.engine.SimpleEngine.popen_uci(os.environ["CALVIN_SF"], timeout=60)
        stockfish.configure({"Threads": 1, "Hash": 64})
    if "c" in which:
        calvin = chess.engine.SimpleEngine.popen_uci(os.environ["CALVIN_ENGINE"], timeout=60)
        calvin.configure({"Hash": 64})


def pool(which):
    return mp.Pool(int(os.environ.get("WORKERS", "1")), initializer=start, initargs=(which,))


def lines(path):
    with open(path, encoding="utf-8") as file:
        return [json.loads(line) for line in file]


def save(path, rows):
    with open(path, "w", encoding="utf-8") as file:
        for row in rows:
            file.write(json.dumps(row) + "\n")


# Games.


class Game:
    """One recorded game, and which side Calvin had."""

    def __init__(self, source, text):
        self.game = chess.pgn.read_game(io.StringIO(text))
        h = self.game.headers
        self.lichess = "lichess.org" in h.get("Site", "")
        white = h["White"] == "calvinbot9000" if self.lichess else h["White"].startswith("calvin")
        self.me = chess.WHITE if white else chess.BLACK
        self.colour = "w" if white else "b"
        self.opponent = h["Black"] if white else h["White"]
        self.source = source
        self.id = h.get("GameId", h.get("Site", "")[-8:]) if self.lichess else f"{source}#{h.get('Round', '?')}"
        # The two games of a pair share a round; Calvin's colour tells them apart.
        self.key = f"{self.id}/{self.colour}"
        score = {"1-0": 1.0, "0-1": 0.0, "1/2-1/2": 0.5}.get(h.get("Result", "*"))
        self.score = score if score is None or white else 1 - score


def games(paths):
    for path in paths:
        source = os.path.basename(path).removesuffix(".pgn")
        with open(path, encoding="utf-8") as file:
            for text in re.split(r"\n(?=\[Event )", file.read()):
                if text.strip():
                    yield source, text


def ending(board):
    """How a finished game ended, by its last position."""
    if board.is_checkmate():
        return "checkmate"
    if board.is_stalemate():
        return "stalemate"
    if board.is_insufficient_material():
        return "insufficient material"
    if board.halfmove_clock >= 100:
        return "fifty-move rule"
    if board.is_repetition(3):
        return "threefold repetition"
    return "other"


# Stockfish on every move.


def white_score(board):
    """Stockfish's score for White; a mate is 10,000 less its distance."""
    if board.is_game_over(claim_draw=False):
        winner = board.outcome(claim_draw=False).winner
        return 0 if winner is None else MATE if winner == chess.WHITE else -MATE
    info = stockfish.analyse(board, chess.engine.Limit(nodes=NODES))
    return info["score"].white().score(mate_score=MATE)


def match_note(node):
    """Calvin's score, depth and seconds, as fastchess notes them."""
    found = re.match(r"\s*([+-]?(?:\d+\.\d+|M\d+))/(\d+) ([\d.]+)s", " ".join(node.comments))
    if not found:
        return None
    text = found.group(1)
    score = round(float(text) * 100) if "M" not in text else -MATE if text.startswith("-") else MATE
    return {"score": score, "depth": int(found.group(2)), "secs": float(found.group(3))}


def lichess_note(node, sign):
    """Calvin's score and depth from the side line lichess-bot records."""
    for line in node.parent.variations[1:]:
        found = re.search(r"\[%eval ([#\-0-9.]+),(\d+)\]", " ".join(line.end().comments))
        if found:
            text = found.group(1)
            score = round(float(text) * 100) if "#" not in text else -MATE if text.startswith("#-") else MATE
            return {"score": sign * score, "depth": int(found.group(2)), "secs": None}
    return None


def analyse_game(job):
    g = Game(*job)
    tc = g.game.headers.get("TimeControl", "")
    clock, more = (float(part) for part in tc.split("+")) if "+" in tc else (None, 0.0)
    nodes = list(g.game.mainline())
    first = 0
    while not g.lichess and first < len(nodes) and " ".join(nodes[first].comments).strip() == "book":
        first += 1
    boards = [node.parent.board() for node in nodes[first:]] + [g.game.end().board()]
    sign = 1 if g.me == chess.WHITE else -1
    scores = [sign * white_score(board) for board in boards]
    rows = []
    for i, node in enumerate(nodes[first:]):
        if boards[i].turn != g.me:
            continue
        if g.lichess:
            note, left = lichess_note(node, sign), node.clock()
        else:
            note, left = match_note(node), None
            if note and clock is not None:
                clock += more - note["secs"]
                left = round(clock, 3)
        rows.append({
            "game": g.id, "source": g.source, "lichess": g.lichess, "opp": g.opponent, "colour": g.colour,
            "score": g.score, "ply": first + i, "move": boards[i].san(node.move), "fen": boards[i].fen(),
            "pieces": len(boards[i].piece_map()), "before": scores[i], "after": scores[i + 1],
            "calvin": note, "clock": left, "tc": tc,
        })
    return rows


def analyse(out, *paths):
    todo = list(games(paths))
    print(f"{len(todo)} games to analyse", flush=True)
    with pool("s") as workers, open(out, "w", encoding="utf-8") as file:
        for count, rows in enumerate(workers.imap_unordered(analyse_game, todo), 1):
            for row in rows:
                file.write(json.dumps(row) + "\n")
            if count % 50 == 0 or count == len(todo):
                print(f"{count}/{len(todo)}", flush=True)


# Grading.


def chances(score):
    """Winning chances from -1 to 1, as Lichess computes them."""
    return 2 / (1 + math.exp(-0.00368208 * max(-MATE, min(MATE, score)))) - 1


def count(board, *kinds):
    return sum(len(board.pieces(kind, colour)) for kind in kinds for colour in chess.COLORS)


def is_endgame(board):
    pieces = count(board, chess.QUEEN, chess.ROOK, chess.BISHOP, chess.KNIGHT)
    return pieces <= 4 or (pieces <= 6 and not count(board, chess.QUEEN))


def grade(row):
    board = chess.Board(row["fen"])
    loss = max(0.0, chances(row["before"]) - chances(row["after"]))
    row["grade"] = ("blunder" if loss >= 0.3 else "mistake" if loss >= 0.2
                    else "inaccuracy" if loss >= 0.1 else "fine")
    decided = abs(row["before"]) >= MATE / 2
    row["loss"] = 0 if decided else max(0, min(row["before"], 1000) - min(row["after"], 1000))
    row["phase"] = "endgame" if is_endgame(board) else "opening" if row["ply"] < 30 else "middlegame"
    row["key"] = f"{row['game']}/{row['colour']}"
    row["unseen"] = bool(row["calvin"]) and row["calvin"]["score"] - row["after"] >= UNSEEN
    return row


# Kinds of blunder.


def balance(board, me):
    return sum(VALUE[p.piece_type] * (1 if p.color == me else -1) for p in board.piece_map().values())


def classify_blunder(row):
    board = chess.Board(row["fen"])
    me = board.turn
    board.push_san(row["move"])
    info = stockfish.analyse(board, chess.engine.Limit(nodes=REPLY_NODES))
    line = info.get("pv", [])[:10]
    score = info["score"].pov(me)
    before = balance(board, me)
    promotes, lost_at = False, None
    for i, move in enumerate(line):
        promotes |= bool(move.promotion) and board.turn != me
        board.push(move)
        if lost_at is None and balance(board, me) <= before - 2:
            lost_at = i
    lost = before - balance(board, me)
    if score.is_mate() and score.mate() < 0:
        kind = "allows mate"
    elif promotes:
        kind = "lets a pawn promote"
    elif lost >= 2:
        kind = "leaves material hanging" if lost_at == 0 else "walks into a combination"
    else:
        kind = "positional or long-term"
    return {**row, "type": kind, "lost_material": lost, "pv": [move.uci() for move in line]}


def classify(moves, out):
    blunders = [row for row in map(grade, lines(moves)) if row["grade"] == "blunder"]
    with pool("s") as workers:
        save(out, workers.map(classify_blunder, blunders, chunksize=1))
    print(f"{len(blunders)} blunders")


# The unseen blunders again, with more search.


def look_again(row):
    board = chess.Board(row["fen"])
    out = {"fen": row["fen"], "played": row["move"], "phase": row["phase"], "after": row["after"]}
    for name, nodes in (("small", SMALL), ("large", LARGE)):
        # A new `game` empties Calvin's table.
        found = calvin.play(board, chess.engine.Limit(nodes=nodes), game=object(), info=chess.engine.INFO_BASIC)
        after = row["after"]
        if board.san(found.move) != row["move"]:
            board.push(found.move)
            after = white_score(board) * (1 if board.turn == chess.BLACK else -1)
            board.pop()
        out[name] = {"move": board.san(found.move), "depth": found.info.get("depth"), "after": after}
    return out


def deeper(blunders, out):
    unseen = [row for row in lines(blunders) if row["unseen"] and not row["lichess"]]
    with pool("sc") as workers:
        save(out, workers.map(look_again, unseen, chunksize=1))
    print(f"{len(unseen)} unseen blunders looked at again")


# Calvin on saved positions.


def judge_position(row):
    board = chess.Board(row["fen"])
    info = calvin.analyse(board, chess.engine.Limit(nodes=JUDGE_NODES), game=object())
    return {**row, "calvin": info["score"].pov(board.turn).score(mate_score=MATE)}


def judge(positions, out):
    with pool("c") as workers:
        save(out, workers.map(judge_position, lines(positions), chunksize=8))


def search_position(row):
    depths = {}
    with calvin.analysis(chess.Board(row["fen"]), chess.engine.Limit(nodes=SEARCH_NODES), game=object()) as found:
        for info in found:
            if "depth" in info and "nodes" in info and "score" in info:
                depths[info["depth"]] = info["nodes"]
    # The last depth was cut short by the limit.
    return {"fen": row["fen"], "nodes": sorted(depths.items())[:-1]}


def search(positions, out):
    middle = [row for row in lines(positions) if not is_endgame(chess.Board(row["fen"])) and abs(row["stockfish"]) < 300]
    with pool("c") as workers:
        save(out, workers.map(search_position, middle[:: max(1, len(middle) // 60)], chunksize=1))


# The report.


def passed_pawns(board, colour):
    """How many passed pawns a side has."""
    enemy = board.pieces(chess.PAWN, not colour)
    found = 0
    for square in board.pieces(chess.PAWN, colour):
        file, rank = chess.square_file(square), chess.square_rank(square)
        ahead = range(rank + 1, 8) if colour == chess.WHITE else range(rank)
        found += not any(chess.square(f, r) in enemy
                         for f in range(max(0, file - 1), min(7, file + 1) + 1) for r in ahead)
    return found


def kind_of_position(board):
    queens, rooks = count(board, chess.QUEEN), count(board, chess.ROOK)
    minors = count(board, chess.BISHOP, chess.KNIGHT)
    if queens:
        return "queens and others" if rooks + minors else "queen ending"
    if not rooks + minors:
        return "pawn ending"
    if not minors:
        return "rook ending"
    if not rooks:
        return "minor-piece ending"
    return "rooks and minor pieces" if rooks + minors <= 4 else "many pieces, no queens"


def rating(results):
    """The CCRL Blitz rating that best explains the scores, and its 95% error.

    `results` holds (opponent's rating, [scores of each pair of games])."""
    def expected(own, other):
        return 1 / (1 + 10 ** ((other - own) / 400))

    total = sum(sum(map(sum, pairs)) for _, pairs in results)
    low, high = 0.0, 5000.0
    while high - low > 0.01:
        own = (low + high) / 2
        told = sum(sum(map(len, pairs)) * expected(own, other) for other, pairs in results)
        low, high = (own, high) if told < total else (low, own)
    slope = sum(sum(map(len, pairs)) * expected(own, other) * (1 - expected(own, other))
                for other, pairs in results) * math.log(10) / 400
    spread = sum(len(pairs) * statistics.pvariance([sum(pair) for pair in pairs]) for _, pairs in results)
    return own, 1.96 * math.sqrt(spread) / slope


def scale(rows, name, put):
    """Calvin's median score for each band of Stockfish's, by phase. Rows are
    (board, Calvin's score, Stockfish's)."""
    edges = (-3000, -300, -150, -50, 50, 150, 300, 500, 1000, 3000)
    bands = collections.defaultdict(list)
    for board, own, other in rows:
        if abs(own) >= 3000 or abs(other) >= 3000:
            continue
        kind = "endgame" if is_endgame(board) else "queens on" if count(board, chess.QUEEN) else "queens off"
        low = max(edge for edge in edges if edge <= other)
        bands[kind, low].append(own)
    for kind in ("queens on", "queens off", "endgame"):
        for low, high in zip(edges, edges[1:]):
            if len(bands[kind, low]) >= 30:
                put(name, f"{kind}, Stockfish {low:+} to {high:+}", statistics.median(bands[kind, low]))


def share(rows, test):
    return 100 * sum(1 for row in rows if test(row)) / len(rows)


def report(folder, *arguments):
    before = {}
    if "--before" in arguments:
        at = arguments.index("--before")
        with open(arguments[at + 1], encoding="utf-8") as file:
            before = json.load(file)
        arguments = arguments[:at] + arguments[at + 2:]
    numbers = {}

    def put(section, name, value):
        numbers.setdefault(section, {})[name] = round(float(value), 2)

    def part(name):
        path = os.path.join(folder, name + ".jsonl")
        return lines(path) if os.path.exists(path) else []

    # The first review marked the end of each game with a line of its own.
    rows = [grade(row) for row in part("moves") if not row.get("end")]
    played = {}
    for g in (Game(*job) for job in games(arguments)):
        if g.score is not None:
            played[g.key] = g
    by_game = collections.defaultdict(list)
    for row in rows:
        by_game[row["key"]].append(row)
    for moves in by_game.values():
        moves.sort(key=lambda row: row["ply"])
    match = [row for row in rows if not row["lichess"]]

    # Strength.
    pairs = collections.defaultdict(lambda: collections.defaultdict(list))
    for g in played.values():
        if not g.lichess:
            pairs[g.opponent][g.id].append(g.score)
    known = [(CCRL[name], list(pairs[name].values())) for name in CCRL if name in pairs]
    if known:
        for author in ("all", "lynx", "blunder", "zahak", "tcheran"):
            some = [(CCRL[name], list(pairs[name].values())) for name in CCRL
                    if name in pairs and (author == "all" or name.startswith(author))]
            if some:
                own, error = rating(some)
                put("strength", f"rating against {author} opponents (CCRL Blitz scale)", own)
                put("strength", f"rating against {author} opponents, 95% error", error)
    for name in sorted(pairs, key=lambda name: CCRL.get(name, 0)):
        scores = [score for pair in pairs[name].values() for score in pair]
        put("strength", f"score against {name}, %", 100 * statistics.mean(scores))

    # Accuracy.
    def accuracy(name, some, of_games=None, kinds=("blunder",)):
        if not some:
            return
        for kind, many in (("blunder", "blunders"), ("mistake", "mistakes"), ("inaccuracy", "inaccuracies")):
            if kind in kinds:
                put("accuracy", f"{name}: {many} per 100 moves", share(some, lambda row: row["grade"] == kind))
                if of_games:
                    per = sum(row["grade"] == kind for row in some) / of_games
                    put("accuracy", f"{name}: {many} per game", per)
        put("accuracy", f"{name}: average centipawn loss", statistics.mean(row["loss"] for row in some))

    def of_games(some):
        return len({row["key"] for row in some})

    every_kind = ("blunder", "mistake", "inaccuracy")
    accuracy("all", rows, of_games(rows), every_kind)
    for phase in PHASES:
        accuracy(phase, [row for row in rows if row["phase"] == phase], kinds=every_kind)
    for name in [*CCRL, "Lichess"]:
        some = [row for row in rows if (row["lichess"] if name == "Lichess" else row["opp"] == name)]
        accuracy(name, some, of_games(some))
    for name, colour in (("White", "w"), ("Black", "b")):
        some = [row for row in rows if row["colour"] == colour]
        accuracy(name, some, of_games(some))
    for low, high in ((0, 10), (10, 30), (30, 60), (60, 1e9)):
        name = f"{low} to {high} s left" if high < 1e9 else f"over {low} s left"
        accuracy(name, [row for row in match if row["clock"] is not None and low <= row["clock"] < high])
    for low, high in ((0, 6), (7, 8), (9, 10), (11, 13), (14, 999)):
        name = f"depth {low} to {high}" if high < 999 else f"depth {low} and more"
        accuracy(name, [row for row in rows if row["calvin"] and low <= row["calvin"]["depth"] <= high])

    # Kinds of blunder.
    blunders = part("blunders")
    for row in blunders:
        # Worked out here again, so that old files need not hold them.
        grade(row)
    if blunders:
        put("blunders", "number", len(blunders))
        put("blunders", "unseen by Calvin, %", share(blunders, lambda row: row["unseen"]))
        for kind in ("positional or long-term", "walks into a combination", "leaves material hanging",
                     "lets a pawn promote", "allows mate"):
            some = [row for row in blunders if row["type"] == kind]
            put("blunders", f"{kind}", len(some))
            put("blunders", f"{kind}, unseen", sum(row["unseen"] for row in some))
            for phase in PHASES:
                put("blunders", f"{kind}, {phase}", sum(row["phase"] == phase for row in some))

        def moved(row):
            board = chess.Board(row["fen"])
            return board.piece_type_at(board.parse_san(row["move"]).from_square)

        every, bad = collections.Counter(map(moved, rows)), collections.Counter(map(moved, blunders))
        for piece in chess.PIECE_TYPES:
            name = chess.piece_name(piece)
            put("blunders", f"{name} moves, % of all moves", 100 * every[piece] / len(rows))
            put("blunders", f"{name} moves, % of blunders", 100 * bad[piece] / len(blunders))
    again = part("deeper")
    if again:
        for name in ("small", "large"):
            nodes = SMALL if name == "small" else LARGE
            fixed = share(again, lambda row: row[name]["after"] - row["after"] >= 150)
            put("blunders", f"unseen ones avoided with {nodes // 1_000_000} million positions, %", fixed)

    # Conversion and defence.
    decided = {key: moves for key, moves in by_game.items() if moves[0]["score"] is not None}
    ahead = {key: moves for key, moves in decided.items() if max(row["before"] for row in moves) >= 300}
    slipped = {key: moves for key, moves in ahead.items() if moves[0]["score"] < 1}
    behind = [moves for moves in decided.values() if min(row["before"] for row in moves) <= -300]
    lost = [moves for moves in decided.values() if moves[0]["score"] == 0]
    if decided:
        put("conversion", "games at +3 or better", len(ahead))
        put("conversion", "of those, not won", len(slipped))
        put("conversion", "of those, drawn", sum(moves[0]["score"] == 0.5 for moves in slipped.values()))
        put("conversion", "of those, lost", sum(moves[0]["score"] == 0 for moves in slipped.values()))
        put("conversion", "games at -3 or worse", len(behind))
        put("conversion", "of those, not lost", sum(moves[0]["score"] > 0 for moves in behind))
        put("conversion", "lost games", len(lost))
        put("conversion", "of those, once a pawn ahead", sum(max(row["before"] for row in moves) >= 100 for moves in lost))
    if slipped:
        given, kinds, long, own_peak = [], collections.Counter(), [], []
        for moves in slipped.values():
            peak = max(moves, key=lambda row: min(row["before"], 3000))
            rest = [row for row in moves if row["ply"] >= peak["ply"]]
            given.append(sum(row["before"] - row["after"] >= 150 and abs(row["before"]) < 5000 for row in rest))
            long.append(len(rest))
            kinds[kind_of_position(chess.Board(peak["fen"]))] += 1
            if peak["calvin"]:
                own_peak.append(peak["calvin"]["score"])
        put("conversion", "moves that gave back 1.5 pawns after the peak, a game not won", statistics.mean(given))
        put("conversion", "games not won, median moves from the peak to the end", statistics.median(long))
        if own_peak:
            put("conversion", "games not won, Calvin's median score at the peak", statistics.median(own_peak))
        for kind in ("queens and others", "queen ending", "rooks and minor pieces", "rook ending",
                     "minor-piece ending", "pawn ending", "many pieces, no queens"):
            put("conversion", f"games not won, at the peak: {kind}", kinds[kind])
    draws = [g for g in played.values() if g.score == 0.5]
    how = {g.key: ending(g.game.end().board()) for g in draws}
    for kind in ("fifty-move rule", "threefold repetition", "insufficient material", "stalemate", "other"):
        if played:
            put("conversion", f"draws: {kind}", sum(found == kind for found in how.values()))
            put("conversion", f"draws: {kind}, from +3", sum(how.get(key) == kind for key in slipped))

    # Judgement in the games.
    pairs_of_scores = [row for row in match
                       if row["calvin"] and abs(row["calvin"]["score"]) < 1000 and abs(row["after"]) < 1000]
    if pairs_of_scores:
        over = collections.defaultdict(list)
        for row in pairs_of_scores:
            board = chess.Board(row["fen"])
            more = passed_pawns(board, board.turn) - passed_pawns(board, not board.turn)
            off = row["calvin"]["score"] - row["after"]
            for name in ("all", row["phase"], "more passed pawns" if more > 0
                         else "fewer passed pawns" if more < 0 else "equal passed pawns"):
                over[name].append(off)
        for name in ("all", *PHASES, "more passed pawns", "equal passed pawns", "fewer passed pawns"):
            put("judgement in games", f"Calvin minus Stockfish, mean, {name}", statistics.mean(over[name]))
        for name in ("all", *PHASES):
            put("judgement in games", f"Calvin minus Stockfish, mean size, {name}", statistics.mean(map(abs, over[name])))
        won = collections.defaultdict(list)
        for row in match:
            if row["calvin"] and 300 <= row["after"] < 5000:
                won[kind_of_position(chess.Board(row["fen"]))].append(row["calvin"]["score"])
        for kind in sorted(won, key=lambda kind: -len(won[kind])):
            put("judgement in games", f"won by Stockfish, Calvin says under +1.5, %, {kind}",
                share(won[kind], lambda score: score < 150))
        noted = [row for row in match if row["calvin"]]
        scale([(chess.Board(row["fen"]), row["calvin"]["score"], row["after"]) for row in noted],
              "scale in games: Calvin's median score", put)
        for low, high in ((-1000, -300), (-300, -100), (-100, 100), (100, 300), (300, 1000)):
            some = [row["score"] for row in noted if row["score"] is not None and low <= row["calvin"]["score"] < high]
            if some:
                put("judgement in games", f"result when Calvin says {low:+} to {high:+}, %", 100 * statistics.mean(some))

    # Judgement on the saved positions.
    judged = part("judged")
    if judged:
        close = [row for row in judged if abs(row["calvin"]) < 1000 and abs(row["stockfish"]) < 1000]
        off = [row["calvin"] - row["stockfish"] for row in close]
        put("judgement on saved positions", "Calvin minus Stockfish, mean", statistics.mean(off))
        put("judgement on saved positions", "Calvin minus Stockfish, mean size", statistics.mean(map(abs, off)))
        wrong = [abs(chances(row["calvin"]) - chances(row["stockfish"])) for row in judged]
        put("judgement on saved positions", "difference in winning chances, mean, 0 to 200", 100 * statistics.mean(wrong))
        won = [row for row in judged if 300 <= row["stockfish"] < 5000]
        put("judgement on saved positions", "won by Stockfish, Calvin says under +1.5, %",
            share(won, lambda row: row["calvin"] < 150))
        scale([(chess.Board(row["fen"]), row["calvin"], row["stockfish"]) for row in judged],
              "scale on saved positions: Calvin's median score", put)

    # Clock and search.
    late = [g for g in played.values() if g.game.headers.get("Termination") in ("time forfeit", "Time forfeit")]
    if played:
        put("clock", "games lost on time", sum(g.score == 0 for g in late))
        put("clock", "games drawn after Calvin or the other ran out of time", sum(g.score == 0.5 for g in late))
        put("clock", "games won on time", sum(g.score == 1 for g in late))
    left = [moves[-1]["clock"] for moves in by_game.values() if not moves[0]["lichess"] and moves[-1]["clock"] is not None]
    if left:
        put("clock", "seconds left at the end, median", statistics.median(left))
        put("clock", "seconds left at the end, least", min(left))
    for phase in PHASES:
        some = [row["calvin"] for row in match if row["calvin"] and row["phase"] == phase]
        if some:
            put("clock", f"seconds a move, {phase}", statistics.mean(note["secs"] for note in some))
            put("search", f"depth, median, {phase}", statistics.median(note["depth"] for note in some))
    growth = []
    for row in part("searched"):
        nodes = dict(row["nodes"])
        growth += [math.log(nodes[depth] / nodes[depth - 1]) for depth in nodes if depth >= 6 and depth - 1 in nodes]
    if growth:
        put("search", "each depth takes this many times the positions of the last", math.exp(statistics.mean(growth)))

    print(f"{len(by_game)} games, {len(rows)} moves of Calvin's after the opening book")
    for section, measures in numbers.items():
        heads = f"{'now':>10}{'before':>10}{'change':>10}" if before else f"{'':>10}"
        print(f"\n== {section:<74}{heads}")
        for name, value in measures.items():
            old = before.get(section, {}).get(name)
            extra = f"{old:>10g}{value - old:>+10.4g}" if old is not None else ""
            print(f"{name:<77}{value:>10g}{extra}")
    with open(os.path.join(folder, "numbers.json"), "w", encoding="utf-8") as file:
        json.dump(numbers, file, indent=1)


if __name__ == "__main__":
    {"analyse": analyse, "classify": classify, "deeper": deeper, "judge": judge,
     "search": search, "report": report}[sys.argv[1]](*sys.argv[2:])
