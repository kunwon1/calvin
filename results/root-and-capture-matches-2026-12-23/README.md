# The matches of steps C7, B5 and A5, on a rented server

Three timed matches through Levy, at most 20,000 games each, 30 at once on an OVH C3-64. All were played on 2026-12-23 (UTC).

| Match | Verdict | Elo | Games |
|---|---|---|---|
| `c7-root-windows` | gains | +33 ± 19 | 906 |
| `b5-only-captures` | gains | +37 ± 20 | 678 |
| `a5-clock-expected-moves` | undecided | -3.6 ± 3.4 | 20,000 |

C7 and B5 are kept. The clock change did not pass, so it stays out. No game was lost on time by either side in any match. The Elo figures of the two that passed probably run high, because a test stops when its result looks good. The whole verdicts are in the `.txt` files here.

What was asked:

| Match | New | Old | Clock | Bounds | The question |
|---|---|---|---|---|---|
| `c7-root-windows` | `706aa90` | `69b817e` | 8 s + 0.08 | [0, 10] | Do aspiration windows and principal variation search at the root gain together? |
| `b5-only-captures` | `b8a80f0` | `706aa90` | 8 s + 0.08 | [0, 10] | Does it gain to generate only captures at the end of the depth, and use the table there? |
| `a5-clock-expected-moves` | `db9b673` | `b8a80f0` | 10 s + 0, played whole | [-5, 0] | Does keeping time back for later moves lose nothing? |

- **`prepare.sh`** puts the job's folder together in `target/cloud-jobs/root-and-captures`. It rents nothing.
- **`job.sh`** is the one of `results/capture-matches-2026-12-23`, but each match has its own clock and bounds.
- **The clock match is last,** because with bounds [-5, 0] it can take longest, and the deadline may stop it.

**The run:** 3 hours 40 minutes, about $3.19, nearly all of it for the clock match. Every build had its `bench` count, and the server deleted itself.

**Tried before renting:** the builds and all matches with 4 games each at 1 s + 0.01 on Windows; and on Linux, with stand-ins for the programs, a whole run, a failing match and a deadline that comes too early.
