"""Rewrites Calvin's own scores in moves or blunders from its units to centipawns.

    python -I centipawns.py FROM.jsonl.gz TO.jsonl

111 units are 100 centipawns (results/centipawns-2026-12-22.txt). Forced
checkmates stay as they are.
"""
import gzip
import json
import sys

PAWN = 111

with gzip.open(sys.argv[1], "rt", encoding="utf-8") as old, open(sys.argv[2], "w", encoding="utf-8") as new:
    for line in old:
        row = json.loads(line)
        calvin = row.get("calvin")
        if calvin and abs(calvin["score"]) < 10_000:
            calvin["score"] = round(calvin["score"] * 100 / PAWN)
        new.write(json.dumps(row) + "\n")
