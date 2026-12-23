# The matches of steps A6 and A8, on a rented server

Eight timed matches through Levy at 8 s + 0.08, bounds [0, 10], at most 20,000 games each, 30 at once on an OVH C3-64. No match has been played yet.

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
