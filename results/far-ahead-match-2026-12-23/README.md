# The match of step C2, on a rented server

One timed match through Levy at 8 s + 0.08, at most 20,000 games, 30 at once on an OVH C3-64, bounds [0, 10]: does it gain not to search positions that are far ahead near the end of the depth? New is `fb765ea` (C1 and C2), old is `b8a80f0` (B5). It has not been played yet.

`prepare.sh` puts the job's folder together and rents nothing. `job.sh` is the one of `results/root-and-capture-matches-2026-12-23`, which was tried on Linux; this folder was tried on Windows with 4 games.
