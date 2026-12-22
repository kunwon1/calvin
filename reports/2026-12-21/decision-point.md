> Written during the work of 2026-12-21 and kept as it was then, apart from this note. Paths under `target/` were working folders on David's computer and are not in the repository; the numbers that matter are in `results/`.

# Calvin: decision point, 2026-12-21

All the measured data so far, what it says, what it does not, and the decisions needed before going on. Estimates are marked as such. Nothing here is committed. The error bars are the usual 95% ranges.

## 1. In one paragraph

The learned evaluation (Kira) has improved quickly, but its gains are slowing: four of the last six learning rounds failed. The search is now the biggest lever. Five standard search steps, built and tested overnight, are worth roughly **+300 Elo** at fast time controls. None of that is on Lichess yet. On Lichess, Calvin 0.2.0 performs at about **2000 against the bot pool**. It beats almost every bot below 1900 and has not won a game against a bot above 2200 (0 wins, 20 losses, 3 draws). One finding needs attention: **on Lichess, 0.2.0 has not shown the large gain over 0.1.0 that our own matches measured.** The samples are small, but it raises a fair question: do gains measured against Calvin itself carry over to other engines?

## 2. The learning rounds (Kira)

| Rounds | What happened |
|---|---|
| 1–8 | Spoiled by two faults (repetition, unfinished endgames); archived |
| 1–10 (restart) | 9 of 10 kept; kira-9 only +13 ± 19 over the old kira-7, so it levelled off |
| Data and size test | More games helped (+109 ± 31 at 4× games, equal time); bigger networks did not |
| 11–20, 64,000 games each | Kept: 11 (+111), 12 (+37), 13 (+59), 14 (+40), 16 (+32), 20 (+21 ± 14). Failed: 15, 17, 18, 19 |
| kira-15 vs kira-9 | +197 ± 17 at 10k positions per move; +259 ± 41 at 6 s + 0.06 |

**What this says:** each new round adds less than the one before. The first four rounds gained 37 to 111 each. The last six gained 32 in one, 21 in another, and failed four times. That is normal for self-play with a fixed recipe. It means more of the same rounds will give less and less.

**A problem that is getting worse: won positions drawn by the fifty-move rule.** In the match at the end of each round, games drawn by the fifty-move rule after one side had a clear lead rose from 10 (round 11) to 58 (round 20). Repetition draws from a lead rose from 5 to 28. In round 20 that is about 4 games in 100 where a lead was thrown away. In the same check, the rook against a bare king was won only 39 times in 100 in round 19 and 77 in round 20. Our earlier note (open item 11) said endgame play was better but not solved. This data says it is still a weakness, and probably a growing share of what holds the rounds back.

## 3. The search (build step 5), measured overnight on this PC

| Step | Elo (10k positions/move) | Games |
|---|---|---|
| Principal variation search | +13 ± 10 | 2,506 |
| Killer moves + history | +46 ± 23 | 638 |
| Null move | +27 ± 17 | 1,052 |
| Late move reductions | +41 ± 22 | 838 |
| Check extension | +37 ± 20 | 796 |
| Root PVS (± aspiration windows) | −9 ± 14 | ~1,870 each, rejected |

At equal time, 8 s + 0.08 per move: the steps up to late move reductions beat 0.2.0 by **+315 ± 61** (214 games), and the check extension added **+22 ± 15** (1,602 games).
At 30 s + 0.3: *(match running at the time of writing; the result goes in section 7)*.

**What this says:** the search was the bottleneck. On Lichess, Calvin searches only about 7 to 9 moves deep in blitz, and the new steps make it see much further in the same time.

**Not yet known:**
- whether the gain holds at longer time controls (only the 30 s check is under way);
- whether it holds against other engines rather than Calvin itself (see section 5);
- the mates test and the plain-search test fail by design under these steps, and need your decision (questions 1 and 2).

## 4. Time management (uncommitted two-limit change)

| Test | Games | Elo | Time losses |
|---|---|---|---|
| 10 + 0.1, cloud | 6,000 | +5.0 ± 6.9 | 0 |
| 60 + 0.6, cloud | 1,200 | +4.0 ± 15.2 | 0 |

The change is safe and probably slightly positive, but it is not proven. On Lichess, Calvin finished its lost games with a median of about 36% of its starting time unused. Its opponents finished with about 39%, so Calvin is no longer clearly hoarding time as it did in its first game. Calvin lost no game on time on Lichess.

## 5. Lichess: all 63 games, 2026-12-21

Results by build:

| Build | Games (no aborts) | Score | Performance (estimate) | Typical opponent |
|---|---|---|---|---|
| 0.1.0 (kira-9) | 13 | 7 / 13 | ~2170 ± ~190 | 2130 |
| 0.2.0 (kira-15) | 48 | 27 / 48 | ~2020 ± ~100 | 1960 |
| 0.2.0, without the 5 wins where the opponent ran out of time | 43 | 22 / 43 | ~1990 | |

Results by opponent rating, both builds:

| Opponent rating | W–L–D |
|---|---|
| under 1600 | 15–1–0 |
| 1600–1900 | 13–0–1 |
| 1900–2200 | 5–5–0 |
| 2200–2500 | 0–11–2 |
| 2500 and up | 0–9–1 |

Current Lichess ratings: blitz 2035 (35 games), rapid 2044 (21, still provisional), bullet 2677 (2 games, both lost; the rating means nothing yet). One game was against a person, a win.

**How the losses happened.** None of these games had a Lichess computer analysis; they only exist if someone requests one on the website, and no one had. So this is from Calvin's own evaluation, saved move by move in each game file:
- **About half (10 of 22 losses) were sudden.** Calvin thought it was level or better, and one opponent move later it was clearly lost: a tactic past its search horizon. These come at moves 12 to 41, often in 3-minute games at depth 7 or less. The new search is aimed squarely at this.
- **The other half were gradual.** No single shock; Calvin slid from level to −2 pawns somewhere between moves 16 and 40 against 2300+ bots. This is understanding (Kira), not search depth.
- Two wins were by the opponent running out of time early (Partner27, AOI-Flow twice) and two by berrycow2, which is now blocked.

**The 0.1.0 vs 0.2.0 puzzle (uncertainty).** In our own matches, kira-15 beat kira-9 by +259 ± 41 at equal time. On Lichess, the newer build scored lower, about −150 with a range of roughly ±215 (my estimate from the two samples above). That is not a clean contradiction:
- 13 games is very few;
- the 0.1.0 games were played while the rating was settling down from 3000;
- the opponents differ.

But it is about two error bars away from what we expected. One known effect could explain part of it: an engine trained on its own games tends to look stronger against its own earlier versions than against strangers. **We have no measurement against any engine except Calvin itself.** That is the biggest gap in our data, and the reason for question 5.

**The refused challenges: solved, nothing to fix.** All 18 refusals since the logging patch say the same thing: "The challenge has been canceled." Another bot challenged while Calvin was busy, gave up waiting, and withdrew. When Calvin's game ended, it tried to accept a challenge that no longer existed. It costs nothing. We could instead decline at once while both slots are busy, so the other bot moves on. That is your call (question 6).

**A small inconsistency:** the bot's Lichess profile says "After games, I wait up to 5 minutes for incoming challenges". Its settings wait 1 minute. You may want to edit that line on Lichess.

## 6. What the data suggests (my proposals, not decisions)

1. **Ship the search next, ahead of more learning rounds.** It is the largest measured gain we have (+300 at fast time controls, against +20 to +40 for a new round), and it costs nothing on the cloud. Commit the five steps one by one, each with its tests and `Bench:` line; then release 0.3.0 and move the bot to it.
2. **Then re-run a few learning rounds with the new search generating the games.** Deeper search makes better training games. The flattening in rounds 15 to 19 may partly come from training games played at a shallow depth. This is an estimate to test, not a known fact.
3. **Tackle unfinished endgames with training games that start from endgames** (open item 11, already planned). The fifty-move draws from a lead are a measured, growing loss. Better search should help with this too, so measure again after step 1 before building anything.
4. **Get an outside yardstick** (question 5), so we stop measuring Calvin only against itself.
5. **Commit the time-management change with the search,** described honestly as safe and not a proven gain.

## 7. The 30 s + 0.3 match (new search vs 0.2.0)

**+313 ± 50 Elo** over 208 games (158 wins, 9 losses, 41 draws), SPRT [0, 10] accepted, no game lost on time, no crashes. The gain measured at 8 s + 0.08 holds at almost four times the time.

## 7a. What was decided (David, later on 2026-12-21)

All the recommendations, with the two-part version for the forced-checkmate test. Recorded as decisions 38 to 44 in PLAN.md section 13, each with its basis and how to undo it. Committed locally, not pushed: the decisions, the time management, the five search steps, and a test of the reduction switch.

## 8. Questions for you

1. **Mates test under late move reductions.**
   - Recommended: allow one ply of slack (mate in N must be found by depth N+1). This keeps the measured strength.
   - Alternative: no reductions at depths below 5. The tests stay strict, but the change has to be measured again.
2. **Plain-search test under the check extension.**
   - Recommended: give the reference search in the test the same "one more ply in check" rule, so both still have to agree exactly.
   - Alternative: switch the extension off in that test only. That needs a setting that exists only for testing.
3. **Order of work.**
   - Recommended: search stack, then release 0.3.0 and the bot switch, then new learning rounds.
   - Alternative: more learning rounds first, then the search.
4. **Time-management change.**
   - Recommended: commit it with the search stack.
   - Alternative: hold it until the move-stability idea from open item 12 is tested alongside it.
5. **An outside yardstick.** Our rules allow other engines as opponents (decision 5), but every engine is a download.
   - Recommended: you pick, or let me propose, two or three open-source engines rated near 2000–2400. Run a short gauntlet here before and after 0.3.0, with every download approved by you first and logged in `PROVENANCE.md`.
   - Alternative: use Lichess alone as the outside yardstick. It is free, but it is noisy and slow: about 50 games a day.
6. **Challenges while busy.**
   - Recommended: leave it as it is. It is harmless.
   - Alternative: decline at once when both slots are busy, so the other bot moves on.
7. **Game analysis.** Lichess analyses a game only when someone clicks "Request a computer analysis" on its page. The API cannot do it for us. A local copy of a strong engine for analysis would be outside chess code, which our rules allow only as an opponent.
   - Recommended: when you want a game looked at closely, click the button and I'll read the result.
   - Alternative: allow one outside engine for analysis only, never for training. That is a new decision for section 13.

## 9. Where the data is
- Lichess: `target/exp/lichess/games.ndjson` (all 63 games, from Lichess), `all.json`, `allsum.txt`, `rows.json`. Game files are in `calvin-tools/lichess-games/`.
- Search experiments: `target/exp/REPORT-2026-12-21.md`, `target/exp/games/`.
- Learning rounds: `results/round-011.txt` to `round-020.txt`.
