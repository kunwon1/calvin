# Files of the outside-engine measurements, 2026-12-21

These are the job scripts, match summaries and games behind:
- `results/outside-yardstick-2026-12-21.txt`, Calvin 0.3.0 and 0.2.0 against Lynx and Blunder;
- `results/network-check-2026-12-21.txt`, the search-by-network grid;
- the game review in `results/game-review-2026-12-21/`.

| Path | What it is |
|---|---|
| `jobs/lynx-job.sh` | The Lynx job in its final form: an engine check, a wrapper for Lynx, skips for pairings already played, a failed pairing does not stop the job |
| `jobs/blunder-job.sh`, `jobs/blunder-8.0.0-job.sh` | The Blunder job, and its follow-up for 8.0.0 with a more patient engine check |
| `jobs/network-check-job.sh` | 0.3.0 with kira-9, through `EvalFile` |
| `jobs/network-check-fourth-cell-job.sh` | 0.2.0 with kira-9 |
| `jobs/stockfish-review-job.sh` | The Stockfish game review (decision 45) |
| `jobs/run-example.sh` | How a job was run |
| `summaries/` | fastchess's summary of every pairing of each run, as the job wrote it |
| `summaries/stopped-30s-run-summary.txt` | The first Lynx run at 30 s + 0.3, stopped because Lynx's time management, built for longer games, played far below its rating (PLAN.md section 14, item 16) |
| `games/calvin-0.3.0-and-0.2.0.pgn.gz` | Every game of 0.3.0 and 0.2.0 at 2 min + 1 s |
| `games/calvin-0.3.0-with-kira-9.pgn.gz` | Every game of the network check, 0.3.0's search with kira-9 |
| `games/calvin-0.2.0-with-kira-9.pgn.gz` | Every game of the grid's fourth cell, 0.2.0's search with kira-9 |
| `summaries/network-check-fourth-cell-summary.txt` | The fourth cell's pairings |

How the jobs evolved during the day is recorded in PLAN.md section 14, item 16: wrong time control, one failed pairing stopping a run, engine checks, log mix-ups. Each job folder also held `inputs/new.tar.gz` and `inputs/old.tar.gz`, made with `git archive` from the tags `v0.3.0` and `v0.2.0`. The opponents were downloaded by the jobs themselves and checked by SHA-256; they are not kept here (PROVENANCE.md, Opponents).
