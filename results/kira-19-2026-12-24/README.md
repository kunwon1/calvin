# The round after kira-18

Steps D3 and E1 of the plan again, one size up. **Run 2026-12-24 on a rented C3-64: 2 hours 56 minutes, about $2.55. `new-256` won and is kira-19.**

## The results

| Match on the clock, 8 s + 0.08 | Games | Elo |
|---|---|---|
| `new-256` against kira-18 | 522 | **+91 ± 23, passed** |
| `new-128` against kira-18 | 554 | **+80 ± 21, passed** |
| `new-256` against `new-128` | 2,990 | **+15 ± 9, passed** |

- **Most of the gain comes from the new games.** With the same width, they are worth 80 Elo: twice the positions, from a stronger player. Twice the width adds 15.
- **The width still pays though it costs speed:** `new-256` looks at about a quarter fewer positions a second.
- Sequential tests that stop early tend to read high, so take 91 and 80 as rough.
- **No game was lost on time.** Both engines were checked to play with their own network, and the engine built there counted the right bench.
- 216 million positions from 2.56 million games; `games.txt` has the fingerprint of each set. To make them again, build `kira-datagen` from commit 560b56c.
- The loss on positions kept aside still fell in the last epoch for both, a little.

## The question

kira-18 shows that twice the width pays on 107 million positions. Do more games by a better player pay again, and does twice the width once more?

| Network | Hidden numbers | Learns from |
|---|---|---|
| kira-18 | 128 | 107 million positions by kira-15 and kira-16 |
| `new-128` | 128 | about 215 million by kira-18 |
| `new-256` | 256 | the same |

## The run

1. **kira-18 plays eight sets of 320,000 games,** seeds 25 to 32, at 2,000 positions a move, with today's search.
2. **Two networks are trained** on all of them, with the lessons of kira-17 and kira-18: half search score, fade 0.998, ten times through.
3. **Each plays kira-18 on the clock:** 8 s + 0.08, bounds [0, 5], at most 6,000 games.
4. **If both pass, they play each other** in the same way.

**What decides:** a network goes into Calvin only if it passes on the clock. If both pass, the last match chooses, or the larger gain if it stays undecided.

**Why the old games are left out:** they are not on any computer, only their seeds are. Making the 107 million again would take as long as making as many new ones, and the new ones come from a player far ahead of kira-15 and kira-16.

**What it cannot tell apart:** more positions from a better player making them.

**How it was run:** `sh results/kira-19-2026-12-24/prepare.sh COMMIT`, then `cargo xtask cloud up c3-64 6` and `cargo xtask cloud run target/cloud-jobs/kira-19`.

**Tried before renting:** the whole job in miniature on Windows with the real programs. Its choice of the best two was tried on real result files of two networks that passed, since that failed in the round before. The tests of the network and the trainer also ran at 256 hidden numbers. Three fail there for harmless reasons: one holds the fingerprint of another width, one allows a rounding of 6.0 units where 256 gives 6.3, and one expects a little more from a training run on a few thousand positions. All three were adjusted when the network was built in.
