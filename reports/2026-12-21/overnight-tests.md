> Written during the work of 2026-12-21 and kept as it was then, apart from this note. Paths under `target/` were working folders on David's computer and are not in the repository; the numbers that matter are in `results/`.

# Overnight report, 2026-12-21

Nothing was committed or pushed. Every engine change below lives only in
`target/exp/<name>/`, a copy of 0.2.0 with one more step each.

## 1. Time management (the two-limit change, uncommitted in the main tree)

| Test | Games | Elo | Likely better | Lost on time |
|---|---|---|---|---|
| 10+0.1, cloud | 6,000 (cap) | +5.0 ± 6.9 | 92% | 0 |
| 60+0.6, cloud | 1,200 (cap) | +4.0 ± 15.2 | 70% | 0 |

Neither run reached a verdict. Both lean slightly positive, and the change
never lost on time. My reading (a proposal, not a decision): the change is
safe and probably worth a few Elo, but it is not the big gain. **Your call:**
commit it as is, or hold it.

Both servers deleted themselves; calvin-dev has no servers left. Cost: about
$1.30 + $1.60.

## 2. Search steps (build step 5), on this PC

Each step was tested against the one before it by SPRT [0, 10] at 10,000
positions per move, the same method as the learning rounds.

| Step | Against | Games | Elo | Verdict |
|---|---|---|---|---|
| Principal variation search | 0.2.0 | 2,506 | +13 ± 10 | accepted |
| Killer moves + history | the above | 638 | +46 ± 23 | accepted |
| Null move (not with only king and pawns) | the above | 1,052 | +27 ± 17 | accepted |
| Late move reductions | the above | 838 | +41 ± 22 | accepted |
| Check extension | the above | 796 | +37 ± 20 | accepted |
| Aspiration + PVS at the root | check extension | 1,872 | −9 ± 14 | rejected |
| PVS at the root alone | check extension | 1,862 | −9 ± 14 | rejected |

Checks at equal clock time (8+0.08), since positions-per-move tests can
flatter changes that cost time:

| Test | Games | Elo |
|---|---|---|
| Stack up to late move reductions vs 0.2.0 | 214 | **+315 ± 61** (172 W, 18 L, 24 D) |
| Check extension vs late move reductions | 1,602 | +22 ± 15 |

So the search alone is worth a few hundred Elo at fast time controls. That
is an estimate from one short match on one PC; the error bar is wide.

No piece values or hand-written knowledge went in: move order uses only the
table's move, "captures and promotions first" (already there), and what the
search itself found (killers, history). Null move is skipped when the side
to move has only king and pawns, a rule about the shape of the position, not
its value.

### Two tests that the stack breaks, needing your decision

1. **Forced checkmates** (`tests/mates.rs`): it demands that a search N plies
   deep finds every mate in N. Late move reductions look less deep at moves
   late in the order, by design, so a few mates in 3 now need 6 plies
   instead of 5 (checked by hand: found at depth 6). Options: allow a ply or
   two of slack in the test, or switch reductions off at shallow depths.
2. **Plain search comparison** (`tests/minimax.rs`): it checks the search
   against one with no shortcuts at exactly the same depth. The check
   extension deliberately looks one ply further in check, so the scores can
   differ. Options: compare at the extended depth, or turn the extension off
   for that test.

Every other test passes on each build.

### Proposed next steps (mine, not decided)
- Turn the accepted stack into a proper commit series, each step with its
  tests, once you have decided on the two tests above.
- A release after that: the strength jump is large enough to be worth one.
- Later search ideas: futility-style pruning needs a margin in score units;
  worth discussing against principle 1 first.

## 3. Lichess bot

- Overnight (from about 00:50 local): about 19 wins, 7 losses, 1 or 2 draws.
- **The lost challenges, found:** when a game ends, the bot accepts the
  challenges that queued up during it, and Lichess refuses them with
  "400 Bad Request" (13 times overnight). I added logging of Lichess's own
  reason (local lichess-bot patch, noted in `config.yml`); it takes effect
  at the next restart between games, so the next failure will say why.
- Version line in the archive: no switch happened, so no new line.

## 4. Where things are
- Experiments: `target/exp/{pvs,order,null,lmr,ext2,asp,rootpvs}`, binaries
  `target/exp/*.exe`, match logs and games in `target/exp/games/`.
- Benches: 0.2.0 651154; pvs 619794; order 560195; null 419462; lmr 258578;
  ext2 495964.
- Cloud results: `target/cloud-jobs/sprt-time/` and `sprt-time-ltc/`.
