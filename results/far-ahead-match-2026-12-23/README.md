# The match of step C2

One timed match through Levy at 8 s + 0.08, at most 20,000 games, bounds [0, 10]: does it gain not to search positions that are far ahead near the end of the depth? New is `fb765ea` (C1 and C2), old is `b8a80f0` (B5). **It gains: +142 ± 37 Elo over 232 games** (`c2-far-ahead.txt`), none lost on time.

The job below was made for a rented server, an OVH C3-64 with 30 games at once. The match was then played on this computer, five games at once, in 15 minutes, because it was free for the night.

`prepare.sh` puts the job's folder together and rents nothing. `job.sh` is the one of `results/root-and-capture-matches-2026-12-23`, which was tried on Linux; this folder was tried on Windows with 4 games.
