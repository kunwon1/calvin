# The matches of steps A6 and A8, on a rented server

Eight timed matches through Levy at 8 s + 0.08, bounds [0, 10], at most 20,000 games each, 30 at once on an OVH C3-64. All were played on 2026-12-22 and 23.

| The question | Verdict | Elo | Games |
|---|---|---|---|
| Null move, with against without | gains | +110 ± 34 | 279 |
| Late move reductions | gains | +113 ± 34 | 245 |
| Killer moves and history | gains | +161 ± 39 | 247 |
| Check extension | gains | +16 ± 12 | 2,303 |
| Principal variation search | gains | +14 ± 11 | 2,766 |
| Principal variation search at the root, not in Calvin yet | gains | +12 ± 9 | 3,244 |
| Aspiration windows, not in Calvin yet | gains | +31 ± 18 | 877 |
| Built without overflow checks | does not gain 10 | -7 ± 12 | 1,551 |

- **No game was lost on time.**
- **The Elo figures are rough**, and those of tests that passed run high, because a test stops when its result looks good. The verdicts are what counts.
- **Each rule was tried alone.** The gains of the two new ones may not add up.
- **The whole verdicts** are in the `.txt` files here.

| Step | Matches | The question |
|---|---|---|
| A6 (`a6.txt`) | seven | Does the version **with** the rule gain? The rules and patches are in `results/search-rules-2026-12-22` |
| A8 (`a8.txt`) | one | Does Calvin gain when built **without** overflow checks? That is what the checks cost |

- **`prepare.sh a6 a8`** puts the job's folder together in `target/cloud-jobs/a6-a8`; either step can be named alone. It rents nothing.
- **To run it:** `cargo xtask cloud up c3-64 12`, which states the price and asks, then `cargo xtask cloud run target/cloud-jobs/a6-a8`. The server deletes itself when the job ends.
- **Everything is built on the server from commit `cc03236`,** Levy and the openings too, so the result does not depend on where `main` is. The job stops if any version's `bench` count differs from the one in `builds.txt`.
- **Results are stored after every match,** and a failed match does not stop the rest (`docs/operations.md`, item 16). A match still running 20 minutes before the server's deadline is stopped and counts as undecided; those after it are not played.
- **The log** shows the score and the games lost on time every 5 minutes.
- **The speed of A8's two builds** is also measured with `bench`, ten times each in turns, while nothing else runs.

**Tried on 2026-12-22 before renting:** the builds and all eight matches with 4 games each at 1 s + 0.01 on Windows; the deadline, a failing match and the storing of results on Linux, with stand-ins for the programs. The set-up of the server itself is that of the earlier jobs.

**First run, 2026-12-22:** no match could start, because the job named fastchess by a relative path; the server deleted itself after about 5 minutes. All nine builds had the right `bench` count there, and without overflow checks `bench` was 2.9% faster (2.71 against 2.64 million positions a second, ten runs each). The path is fixed, and the failure and the fix were both seen in the Linux rehearsal.

**Second run, 2026-12-23 (UTC):** everything was played in 2 hours 13 minutes, for about $1.95, and the server deleted itself. Without overflow checks `bench` was 1.1% faster (3.49 against 3.45 million positions a second, ten runs each, `speed.txt`).
