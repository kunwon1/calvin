# The matches of steps C7, B5 and A5, on a rented server

Three timed matches through Levy, at most 20,000 games each, 30 at once on an OVH C3-64. No match has been played yet.

| Match | New | Old | Clock | Bounds | The question |
|---|---|---|---|---|---|
| `c7-root-windows` | `706aa90` | `69b817e` | 8 s + 0.08 | [0, 10] | Do aspiration windows and principal variation search at the root gain together? |
| `b5-only-captures` | `b8a80f0` | `706aa90` | 8 s + 0.08 | [0, 10] | Does it gain to generate only captures at the end of the depth, and use the table there? |
| `a5-clock-expected-moves` | `db9b673` | `b8a80f0` | 10 s + 0, played whole | [-5, 0] | Does keeping time back for later moves lose nothing? |

- **`prepare.sh`** puts the job's folder together in `target/cloud-jobs/root-and-captures`. It rents nothing.
- **`job.sh`** is the one of `results/capture-matches-2026-12-23`, but each match has its own clock and bounds.
- **The clock match is last,** because with bounds [-5, 0] it can take longest, and the deadline may stop it.

**Tried before renting:** the builds and all matches with 4 games each at 1 s + 0.01 on Windows; and on Linux, with stand-ins for the programs, a whole run, a failing match and a deadline that comes too early.
