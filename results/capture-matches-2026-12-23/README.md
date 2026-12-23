# The matches of steps B3 and B4, on a rented server

Two timed matches through Levy at 8 s + 0.08, bounds [0, 10], at most 20,000 games each, 30 at once on an OVH C3-64. Both were played on 2026-12-23 (UTC), and both changes are kept.

| Match | New | Old | The question | Verdict | Elo | Games |
|---|---|---|---|---|---|---|
| `b3-capture-order` | `9a23803` | `7a5c9fb` | Does it gain to try captures in order? | gains | +50 ± 24 | 503 |
| `b4-every-capture` | `69b817e` | `9a23803` | Does it gain to follow every capture that loses nothing? | gains | +73 ± 29 | 412 |

- **`prepare.sh`** puts the job's folder together in `target/cloud-jobs/captures`. It rents nothing.
- **To run it:** `cargo xtask cloud up c3-64 6`, which states the price and asks, then `cargo xtask cloud run target/cloud-jobs/captures`. The server deletes itself when the job ends.
- **`job.sh`** is the one of `results/server-matches-2026-12-22`, but it builds commits instead of patches. The job stops if a build's `bench` count differs from the one in `builds.txt`.

**Tried before renting:** the builds and both matches with 4 games each at 1 s + 0.01 on Windows; and on Linux, with stand-ins for the programs, a whole run, a failing match and a deadline that comes too early.

**The run:** 13 minutes, about $0.22 for the server's 15 minutes. No game was lost on time, every build had its `bench` count, and the server deleted itself. The Elo figures are rough and probably run high, because a test stops when its result looks good.
