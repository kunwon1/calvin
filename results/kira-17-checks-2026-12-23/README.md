# Checks of the build with kira-17

What has to be known before the network of `results/hundred-million-positions-2026-12-23/` is released. **Run on 2026-12-23: nothing holds it back.** 3 hours 22 minutes and about $2.90 on an OVH C3-64, deleted at the end.

| Check | Result |
|---|---|
| New piece values against the old, 8 s + 0.08 | -7.3 ± 8.7 over 3,000 games, undecided |
| Against release 0.4.0, 30 s + 0.3 | **+177 ± 37** over 300 games |
| Against seven outside engines, 2 min + 1 s | about **2950 ± 45** on the CCRL Blitz scale; 0.4.0 was 2750 ± 34 |

No game was lost on time and none ended by a crash or an illegal move. The review by Stockfish is in `results/game-review-calvin-0.5.0-2026-12-23/`.

**The new piece values may cost a little.** The match does not show that they do, nor that they do not: the interval runs from -16 to +1. They are kept because decision 47 has them read out of the network that is built in, and because every other check was made with them in place. It is a reason to look again at how they are read out when the next network comes.

## What was planned

1. **`piece-values`:** the piece values are read out of the network again for every new one (decision 47): pawn 96, knight 323, bishop 360, rook 491, queen 828, where kira-15 gave 84, 277, 320, 461 and 840. The build plays itself with the old values, at 8 s + 0.08, bounds [-5, 0], at most 3,000 games. It asks whether the new values lose anything.
2. **`release`:** 300 games against release 0.4.0 at 30 s + 0.3, as every release was compared with the one before.
3. **The game review** of `results/game-review-tool/`, compared with that of 0.4.0: 100 games against each of seven outside engines at 2 min + 1 s, judged by Stockfish (decision 45: judging only).

**What would decide:** the release is held back if a check shows the new build to be weaker, or games lost on time or by a crash.

**To run it:** `sh results/kira-17-checks-2026-12-23/prepare.sh COMMIT`, then `cargo xtask cloud up c3-64 6` and `cargo xtask cloud run target/cloud-jobs/kira-17-checks`.

**Tried before renting:** the job is that of the review of 0.4.0 with one stage more. The new parts were run on Linux with stand-ins, one match failing on purpose.

**The unit of the scores shown** was fitted at home before this: 100 centipawns are 118 of the network's units, where they were 111 with kira-15. From 3,200 games between kira-17 and the other network trained with it, at 10,000 positions a move, where the clock plays no part: +115.5 is an even chance for the one and +96.5 for the other, in the old unit. kira-17 lost that match by 12 ± 11 Elo, which pushes the two figures apart, so their mean counts.

**A first try on a desktop was thrown away:** by mistake two matches ran at once, eight games on six processors, and both sides lost games on time.
