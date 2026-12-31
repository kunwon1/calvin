# Journal

What was done and measured, in order. Entries are kept as they were written; later corrections are added as new entries. The plan is in [`PLAN.md`](../PLAN.md), the decisions in [`decisions.md`](decisions.md).

Until 2026-12-21 this was section 2.4 of `PLAN.md`.

**Build step 1, 2026-12-19: written and checked on David's machine. Major milestone 1 is met.**

- A full game of Calvin against itself finished in Arena 3.5.1 (204 moves, draw) and in Cute Chess (143 moves, draw), both on Windows 10.
- 1,000 games against itself under fastchess v1.8.3-alpha at 8 seconds plus 0.08 per move: no illegal moves, crashes or lost games on time. Command: `cargo xtask self-play 1000`.
- All published move counts in the suite match, to depth 5 or 6.
- `DEVIATIONS.md` is empty.
- Published at https://github.com/kunwon1/calvin. All ten CI jobs pass, including tests on Linux, Windows and macOS.
- Not yet done: branch protection on `main` (7.4), and the first run of the weekly scheduled workflow.

**Build step 2, 2026-12-19: written and checked on David's machine.**

- Alpha-beta search with iterative deepening, a transposition table, an exchange search at the leaves, time management and `bench`. Kira is a network of random numbers behind a plug-in interface.
- The search gives exactly the score of a search without shortcuts, and finds every forced checkmate in one to three moves from our own generator.
- 100 games against itself under fastchess at 8 seconds plus 0.08 per move: no illegal moves, crashes or losses on time. Against the random mover of build step 1, at 2 seconds plus 0.02: 40 wins in 40 games, all by checkmate. That shows the search works, not how strong it is.
- At 2 seconds plus 0.02, with five games at once on this PC, about 1 game in 100 is still lost on time (2 in the last 200, none in the 100 before). Single moves then arrive up to 0.2 seconds late. On a quiet machine Calvin was never more than about 9 milliseconds late, so the likely cause is the busy PC.
- A finding: without piece values, following every capture at the leaves takes millions of positions when many pieces face each other. Calvin follows only recaptures after the first capture. Learned piece values (section 4, build step 5) may allow something better.

**Build step 3, 2026-12-20: written and checked on David's machine. One full loop has run.**

- Kira is updated move by move, networks are files, and Calvin loads one through the option `EvalFile`.
- The first round: 6,000 games by the random network gave 688,058 positions, and training on them took seconds. At 20,000 positions a move, the trained network beat the random one by 99 games to 1.
- From results alone, the trained network ranks the pieces queen, rook, bishop, knight, pawn. In its own units, taking one off the starting board is worth 105, 89, 47, 43 and 40.
- The trainer handles about 1.2 million positions a second on this processor, several times the target in 3.3 for the graphics card. With networks this small, generating games is the bottleneck, not training. Proposal: leave the CUDA port until training time is a real problem.
- The built-in network was still the random one. Build step 4 replaced it.

**Build step 4, begun 2026-12-20.**

- Levy runs learning rounds. The first eight gave seven networks that won their matches. They are in `archive/`, because their lessons were spoiled by two faults, found after David noticed an odd draw:
  - Calvin gave away won games by repetition, because a score remembered from the first time a position came up hid the coming draw. In the match of round 7, about one game in seven was a lead given away.
  - Calvin could not finish won endgames, and those draws taught Kira that a queen or rook against a bare king is doubtful.
- Five ways to fix the first were measured over 2,000 games each, at 10,000 positions a move, against the engine as it was. Remembering recurring positions separately gained 11 Elo (± 7) and cut draws by repetition from a lead from 149 to 12. Not remembering any score that rests on a repetition lost 8 (± 7), not trusting the table in the first two moves changed nothing measurable (−6 ± 9), not trusting it at all lost 23 (± 10), and separate memory near the fifty-move limit changed nothing (0 ± 3).
- Letting results fade by 0.2% for every move still to go gained 42 Elo (± 19) over 1,000 games, from the same training games.
- Every round now records how its games ended and how often the new network finishes won endgames.
The ten new rounds gave nine networks that won their matches. The best, kira-9, is built into Calvin.
- **Retraining has not shown a gain in strength.** At 10,000 positions a move, on the fixed engine, kira-9 scored 51.9% against the old kira-7 over 1,000 games: +13 Elo, ± 19. Both series levelled off at about the same strength, which suggests that something else is the limit: the size of the network (64 hidden numbers) or the number of games in a round (6,000). Not tested yet.
- Won endgames are finished more often than by the old networks, but not steadily: over the ten rounds, a rook against a bare king was won between 24 and 99 times in 100.

**Time management fixed, 2026-12-20,** after David saw White take 37 seconds over its first move in a five-minute game, and later lose a won game by playing without looking once its time ran low.
- Three faults: Calvin started depths it could not finish, threw away an unfinished depth entirely (74% of the thinking in a five-minute game), and with 10 milliseconds or less left played the first legal move unsearched.
- The fix: an unfinished depth's best move counts; a depth is started only if it is expected to finish, at five times the last; one move may use at most twice its share (was four times), so a five-minute game's first move takes at most 20 seconds; and one depth is always searched.
- New against old, 400 games each, kira-9 on both sides: at 6 seconds a game, +32 Elo ± 28; at 4 seconds plus 0.04 a move, +26 ± 30. The old version lost 7 games on time, the new one none.
- Without the rule about starting depths, the new version scored 31% against the full fix over 400 games, 51 of its losses on time: the rule matters mostly for keeping time on the clock.
- Searches limited by positions, as in training and network matches, also keep an unfinished depth's move now, so future rounds play slightly differently from past ones. Searches to a fixed depth, and so the `bench` fingerprint, are unchanged. A fixed time per move is now used in full.
- Fast games only; the gain at five minutes is not measured. Results in `results/time-management-2026-12-20.txt`.

**Cloud servers, first part of the tooling, 2026-12-20.** `cargo xtask cloud status`, `reap` and `down` list and delete servers in the OVH project calvin-dev through OVH's own `ovhcloud` program. Nothing creates servers yet. The safeguards are in section 12.3; tested against a pretend OVH and against the real, empty project.

**How much data, and how big a network, 2026-12-21.** The experiment from the end of build step 4, run on this computer on 2026-12-20 and again as the first job on a rented C3-64 (43 minutes, about $0.65). Results in `results/data-and-size-2026-12-21.txt`.
- More training games is the larger gain: about +50 Elo at twice the games and +70 to +80 at four times, at equal positions; +109 ± 31 at four times, at equal time.
- Networks of 128 and 256 hidden numbers gain nothing over 64 at either amount of data, and lose at equal time, being slower. Trained on four times the games, they also failed to win queen against king in 8 to 22 games of 100, in both runs.
- Decided by David (decision 34): keep 64 hidden numbers, and make several times as many training games a round, on rented servers (72,000 games took 4½ minutes on one C3-64).
- The generated games came out byte for byte the same on both machines; the trained networks did not. Training already splits each batch into a fixed six parts whatever the thread count, so the likely cause is the operating system's maths library: the trainer's `exp`, `ln_1p` and `powf` come from it, and Windows and Linux round them slightly differently. (Claude first blamed the thread count, wrongly.)

**How many games a round, 2026-12-21.** One round from kira-9 on a C3-64 (24 minutes, about $0.35), each size its own run: against kira-9 at 10,000 positions a move, 6,000 games gave −7 ± 14 Elo, 12,000 +13, 24,000 +28, 48,000 +45, 64,000 +76 ± 15; at equal time, 24,000 gave +34 ± 30 and 64,000 +142 ± 33. The gain had not levelled off by 64,000. Training is now repeatable across machines: this computer retrained the 6,000 network from the server's data and got the same bits. Results in `results/round-size-2026-12-21.txt`.

**Learning rounds 11 to 20, and Calvin 0.2.0, 2026-12-21.** Ten rounds of 64,000 games from kira-9 on one C3-64 in 51 minutes, about $0.75; a first attempt stopped in round 19 when fastchess failed without saying why, and lost its results with it. Two fixes followed: the job brings back what exists however it ends, and Levy keeps everything fastchess says, both streams, in `round-NNN.log`. The rerun repeated the first attempt's games, networks and decisions exactly, ran round 19 past the point of failure without trouble, and kept six networks, kira-10 to kira-15. kira-15 beat kira-9 by 197 ± 17 Elo at 10,000 positions a move (2,000 games) and by 259 ± 41 at 6 s + 0.06 s (400 games); it finishes won endgames about as well (queen 98, rook 77 of 100). It is built into Calvin 0.2.0, the first release (decision 37), whose programs a GitHub workflow builds into a draft release. Results in `results/round-011.txt` to `round-020.txt` and `results/kira-15-vs-kira-9-2026-12-21.txt`.

**First Lichess game, 2026-12-21.** `calvinbot9000`, upgraded to a bot account by David, played its first game through lichess-bot on this computer (casual, 5+2), against pawnocchio_bot (rated 3040): lost in 60 moves. Calvin was level for about 16 moves, then was slowly outplayed and lost a pawn; the opponent's passed a-pawn decided it. Calvin finished with 1 minute 40 seconds of its 5 minutes unused while the opponent had 6 seconds, searching only 7 to 9 moves deep: time management keeps too much back in a real game (see 12, "spend less time when the best move stays the same", and the reverse). Lichess starts every bot at a provisional 3000, so its first opponents are far stronger than Calvin until the rating settles.

**Major milestone 2 is met, 2026-12-20.** Calvin checkmated David in Cute Chess, with the network from the single round of learning in build step 3. The time control was not recorded.

**Build step 5 begun, 2026-12-21: five search steps, each kept by an SPRT match.** Built and measured overnight on this computer, each against the one before at 10,000 positions a move, SPRT [0, 10]; committed one by one after the decision point (decisions 38 to 40):

| Step | Elo | Games |
|---|---|---|
| Principal variation search | +13 ± 10 | 2,506 |
| Killer moves and history | +46 ± 23 | 638 |
| Null move, not with only king and pawns | +27 ± 17 | 1,052 |
| Late move reductions | +41 ± 22 | 838 |
| Check extension | +37 ± 20 | 796 |

- At equal time, 8 s + 0.08: the first four together beat 0.2.0 by +315 ± 61 (214 games), and the check extension added +22 ± 15 (1,602 games). Gains against Calvin itself; against other engines they may well be smaller (decision 42).
- Rejected: principal variation search at the root, with or without aspiration windows (−9 ± 14 each, about 1,870 games).
- The forced-checkmate test now has a strict part without reductions and a part with them that allows two plies of slack (decision 38). The plain-search comparison extends in check as the search does (decision 39).
- `bench` went from 651,154 to 495,964 positions.
- The two-limit time management is committed too, as safe rather than a gain (decision 41).
- All five steps together against 0.2.0 at 30 s + 0.3: +313 ± 50 over 208 games (158 wins, 9 losses, 41 draws), SPRT accepted, no time losses. Results in `results/search-steps-2026-12-21.txt` and `results/time-management-2026-12-21.txt`.
- These, with kira-15 unchanged, are Calvin 0.3.0. Next: move the Lichess bot to it, then learning rounds with the new search making the games (decision 40).

**First measurement against other engines, 2026-12-21** (decision 42). 0.3.0 and 0.2.0 each played four versions of Lynx and three of Blunder (both MIT, from their authors' releases), 100 games per pairing at CCRL's 2 min + 1 s, on rented servers (about $4.40 in all). On the CCRL Blitz scale, by our own estimate: **0.3.0 about 2500 ± 35, 0.2.0 about 2150 ± 36**; the two authors' engines agree within a few points. The search's gain held against strangers: about +350, against +313 ± 50 measured against 0.2.0 itself. No time losses. Results in `results/outside-yardstick-2026-12-21.txt`; the harness lessons are in section 14, item 16.

**First game review with Stockfish, 2026-12-21** (decision 45: Stockfish judges moves, nothing else). All 731 games of 0.3.0 against other engines (700 match games at 2 min + 1 s, 31 on Lichess), 46,137 moves after the opening book, at 250,000 nodes a position on a rented server (13 minutes, about $0.20). Per game: 0.68 blunders, 0.84 mistakes, 2.57 inaccuracies; average loss 44 centipawns a move. Findings, by cost: won positions not converted (46 games from +3 not won, 33 drawn, mostly by the fifty-move rule and repetition), middlegame blunders Calvin does not see (2.05 per 100 middlegame moves, three to four times other phases; 278 of 498 blunders unseen), few short tactics among blunders (53 of 498), the opponent's passed pawns undervalued (about 30 centipawns more optimism), pawn moves over-represented among blunders. Full report, scripts and data in `results/game-review-2026-12-21/`.

**Search and network measured separately, 2026-12-21.** 0.3.0's search with the older network kira-9 against four outside engines: about 2150 ± 51 on the CCRL Blitz scale, against 2500 with kira-15 and 2150 for 0.2.0's search with kira-15. The network gain held against other engines, about +350 against +259 ± 41 in self-play. The fourth cell, 0.2.0's search with kira-9, came out at about 1760 ± 45, so search and network were each worth about 350 to 390 and together about 740, and to the precision of the test (about ± 85) the two simply add up. Results in `results/network-check-2026-12-21.txt`; about $2.65 of server time for the two runs. The day's reports (overnight tests, decision point, release notes of 0.3.0) are kept in `reports/2026-12-21/`.

**Audit, 2026-12-21.** At David's request, an outside review of the whole project: the Rust, the chess, the plan and the restrictions, with reading of what engine authors publish. The report is `reports/2026-12-21/audit.md`, and the full record of the session `reports/2026-12-21/audit-session.md`.
- Four faults filed as issues 1 to 4: null-move pruning never succeeds at depth 6 or more when Calvin is ahead; `bench` is too shallow to notice; the weekly fuzz run repeats itself; `score cp` is not in centipawns.
- The first was confirmed by a test (not yet in the repository): with a material-count evaluator and White three pieces ahead, the null move at depth 6 with a positive score to beat gave up after 2 positions, and succeeded after 100 once two passes in a row were forbidden. Its effect on strength is not measured. Positions to finish depth 11 from three middlegames, released against patched: over 72 million (stopped) against 38.3 million, 6.7 against 9.1 million, 12.2 against 10.3 million.
- Decisions 47 to 55 followed, and `PLAN.md` was rewritten around a new order of work. Its old sections moved to `docs/`.
- No engine code changed. Calvin is still 0.3.0.

**A deeper `bench`, 2026-12-21** (step A2, issue 2). `bench` searches 24 positions to depth 7, where it searched 16 to depth 5. The positions come from Calvin's own self-play games instead of random moves, one from each game, evenly spread from opening to ending; `cargo xtask find-bench-positions` found them. The engine plays exactly as before.
- Depth 7 is the least at which every rule acts: the two-ply reduction and a pass answered by a pass need depth 6 one move below the root. Deliberate changes to the search, tried on the new positions:

| Change | Depth 5 | Depth 6 | Depth 7 |
|---|---|---|---|
| None | 618,711 | 1,589,438 | 4,499,877 |
| Two-ply reduction from the tenth move, not the ninth | the same | the same | 4,508,380 |
| No two-ply reduction | the same | the same | 4,590,790 |
| Null move from depth 4, not 3 | 712,900 | 2,046,206 | 5,832,275 |
| Never pass twice in a row (issue 1) | the same | the same | 4,187,442 |

- It takes about 3 seconds, not the one second the plan asked for: at one second either the depth or the spread of positions would have had to go.

**The weekly fuzz run gets new input, 2026-12-21** (step A8, issue 3). `cargo xtask fuzz` takes a seed and prints the command that repeats the run before it starts. The weekly run uses its GitHub run number as the seed; the quick run in `cargo xtask ci` keeps seed 1, so checks stay repeatable.

**Levy plays build against build, 2026-12-21** (step A3, issue 8 part 1). `levy match` sets two programs against each other on the clock and writes a result with the game-pair counts, each build's `bench` count and file fingerprint, and the games each side lost on time. Tried with 16 games of 0.3.0 against 0.2.0 at 1 s + 0.01 on a busy computer, only to see it work: 11 of them were lost on time, so nothing is read into the score. Then the real one, on an otherwise idle computer: 0.3.0 against 0.2.0 at 30 s + 0.3, which had been +313 ± 50 by hand, came out at +278 ± 50 in 214 games, none lost on time (`results/levy-first-match-2026-12-21.txt`).

**Null-move pruning works when Calvin is ahead, 2026-12-22** (step A1, issue 1). The search never passes twice in a row, and does not look for repetitions across a pass. The test from the issue fails without the fix and passes with it. Levy's timed match at 8 s + 0.08, bounds [-5, 0], accepted "not worse" after 3,210 games: 1,195 won, 1,077 lost, 938 drawn, +13 ± 10 Elo, none lost on time. The match was set to show that the fix does not lose, and stopped as soon as it had, so the size of the gain is only rough (`results/null-move-2026-12-22.txt`). `bench` went from 4,499,877 to 4,187,446 positions.

**Small repairs to the checks, 2026-12-22** (step A8). Every CI job has a time limit, and a test fails if one is left out. The Miri job fails if a group of its tests is empty. A release is built only from a commit that CI has passed, and only if that commit declares a `Bench:` count. The deviation check sees a lint switched off under a condition (`cfg_attr`), on one line or several. The new workflow steps were tried by hand, on saved output and against past runs; they have not yet run on GitHub. Still open in A8: what overflow checks cost.

**Rejected: keeping time back for a hundred moves, 2026-12-22** (step A5). Where the increment does not cover the `Move Overhead`, the budget kept back the difference for 100 more moves, up to three quarters of the time left. In a simulated ten-minute game that loses 0.2 seconds a move, the clock then lasts about 204 moves instead of 138. But Levy's timed match at 10 s without increment, bounds [-5, 0], found it worse after 2,536 games: 812 won, 958 lost, 766 drawn, -20 ± 11 Elo (`results/clock-no-increment-2026-12-22.txt`). Neither side lost a game on time, so the match showed only the cost of the time kept back, not what it is for. At 10 s the default overhead of 10 ms is also three times as large a part of the clock as 0.2 seconds is of ten minutes. The code is not in the engine, and the fault is still there. Next to try: the plan's own rule, only the moves still expected.

**Scores in centipawns, 2026-12-22** (step A4, issue 4). `score cp` now means what other programs take it to mean: 100 is an even chance of winning. The search and the training keep the network's own unit; only what is shown is converted, and `bench` does not change.
- **The factor:** 111 units to 100 centipawns, fitted by `levy centipawns` to the scores the fixed build gave in the 3,210 games of the null-move match. A test fits it again from the table in `results/centipawns-2026-12-22.txt`. A new network needs a new factor.
- **It is one number for something that varies.** Every game counts once. Counting every position once instead gives 146, because long level endings then weigh most. By stage of the game the even score rises from about 65 units in the first ten moves out of the book to over 200 after the forty-fifth. Games without increment gave 141. So 100 centipawns is an even chance on average, not in every position.
- **The game review's tables** were worked out again (`results/game-review-2026-12-21/centipawns.md`). The unit explains a tenth of the gap between Calvin's scores and Stockfish's; the rest is real.
- **Adjudication** at the conventional thresholds is on in `levy match`. Replayed over the finished null-move match, it would have changed 21 of 3,210 results, moved the estimate from +12.7 to +12.1 Elo, and saved a tenth of the thinking time. In the match without increment it would have changed 45 of 2,536 and moved it from -20.0 to -24.2. Builds from before today show scores a tenth higher, so in a match against one the limits are not quite the same for both; a loss needs both sides to agree.

**The first profile, 2026-12-22** (step A7, issue 7). The search looks at 76% more positions a second, 2.56 million against 1.45 on this computer, and makes the same choices; Levy's timed match gave +118 ± 26 Elo over 540 games. `PERFORMANCE.md` has the profile from before and after and what each change gained.
- The issue listed six suspects from reading the code. Asking for memory while ordering moves was one, and was worth 17%. The largest cost, clearing an empty list of moves at every position, was not among them: it was 23% of the time, and removing it gained 32%.
- The usual profilers needed a download or an administrator, so a small one was written, `results/profile-2026-12-22/sample.py`. It uses only what Windows has.
- Issue 7 stays open for its items about the exchange search, which step B5 rewrites.

**The tooling on standard crates, 2026-12-22** (step A9, issue 5). Everything on the issue's list outside `xtask/src/cloud/`, which waits for issue 6. The engine still has no third-party code.
- **Command lines** are read by `clap`, in `xtask`, `levy`, `kira-datagen` and `kira-train`. All but `xtask` now take `--name value` instead of `name=value`, and a learning round is `levy learn`. `--help` lists everything.
- **`unsafe` and lint exceptions** are looked for in the tokens that `proc-macro2` finds, not in lines of text. `syn` was the plan, but to it the inside of a macro is only tokens too. The old check missed an `allow` that stood on a line of its own after another attribute in a `cfg_attr`; a test for that failed before and passes now.
- **The fuzz run** gets its damage from `proptest`, which then looks for the least damage that still fails. With a fault planted in the position parser, the old and the new run both found it with each of three seeds, but only the new one said which input did it. It is 1.7 times as slow. It still has no feedback from coverage: that needs `cargo-fuzz`, a nightly compiler and an entry point with `unsafe`.
- **Licences:** `reuse` runs in CI beside our own check, which stays because it needs no Python before a commit and is stricter about source files.
- **Temporary folders** in tests come from `tempfile`, which removes them even when a test fails.
- **Kept, with the reason beside the code:** reading what fastchess says (its saved file has no decision and no estimate), reading game records (chess crates are not allowed), and reading the coverage report (three kinds of line).

**Piece values from Kira, 2026-12-22** (step B1). Pawn 1.00, knight 3.30, bishop 3.81, rook 5.49, queen 10.00; a pawn is 84 of the network's units. `cargo xtask find-piece-values` takes each piece off each of 4,038 saved positions and averages how much worse Kira thinks its owner then stands. The search does not use the values yet, so `bench` is the same.
- **They are steady where they should be.** Another 400 games with other seeds gave 3.25, 3.78, 5.49 and 9.99. The seven networks from Kira 9 to Kira 15 all put the pieces in the same order, and the values against a pawn grew slowly, a knight from 2.76 to 3.30. No kind of piece was worth less than nothing on average anywhere.
- **They change with the stage of the game**, mostly because a pawn is worth more later: 64 units with 23 to 32 pieces on the board, 101 with 13 to 22, 154 with 3 to 12. In the last group a knight is 1.97 pawns and a queen 5.91. Kira's score also flattens when one side is far ahead, which makes every piece look smaller there. One set of values is an average over all of this.
- **To watch in step B2:** half a pawn between bishop and knight means that an exchange search will call bishop for knight a loss. Whether that helps is for the match to say.
- The positions are a saved file and not played again each time, because the games depend on the search: any change to it would have changed the values.

**An exchange evaluation, 2026-12-22** (step B2). `exchange` adds up the captures on one square, each side always taking with its least valuable piece and stopping when going on does not pay. The search does not use it yet, so `bench` is the same.
- **Checked against the rules.** A test plays out every legal way to go on capturing on the square. Over the 6,806 captures in the 4,038 saved positions the two agree on 99.7%. Those positions are quiet, so the test also takes every position one move later, 283,911 captures: 99.5% have the same value, and 99.8% the same answer to whether the capture loses material.
- **What it gets wrong** is what it does not look at: in the cases read, mostly pinned pieces and checks. Seeing pins would cost time at every call for a few captures in a thousand, so it is left out.
- **It takes about 40 ns a capture** on this computer, where finding the legal moves of a position takes about 250.

**Captures in order, 2026-12-22** (step B3). Captures that do not lose material come first, the most valuable prize first and then by how often such a capture ended a search. Those that lose material wait until after the killer moves. `bench` went from 4,187,446 to 3,163,543 positions.
- **It saves time, not only positions.** `bench` takes 1.51 seconds where it took 1.79. Over 79 positions from last review's games, searched to depth 9, the total time fell by 25% and the typical position's by 16%. Each position costs more: 2.09 million a second against 2.34.
- **What each part does**, by leaving it out: with losing captures last of all, `bench` counts 3,373,833; without the capture history, 3,186,689, which takes as long. So the history does little yet. It stays because the plan names it, and the match judged the whole.
- **Sorting mattered.** The first version compared four things for each pair of moves and gained only 4% in time. Packing them into one number gained the rest.
- When exchanges are played out, the captures are ordered the same way, but none is skipped yet; that is step B4.

**Every capture followed, 2026-12-22** (step B4). Where the depth runs out, captures on every square are followed, not only recaptures on one, and those that lose material are left out. `bench` went from 3,163,543 to 2,959,227 positions.
- **What it could not see before:** a rook takes a free pawn, and the reply wins a knight on another square. A test for that failed before and passes now.
- **It costs less, not more**, which was not expected. Over the 79 positions of step B3, to depth 9, the total time fell by another 6% and the typical position's by 4%. Leaving out losing captures saves more than looking at the other squares costs.
- **It needs a limit.** Without one, a position with nine queens on each side did not end within minutes, because queens can trade evenly almost without end, and Calvin does not look at the clock before its first depth is done. After six moves the old rule takes over: only the square of the last move. With a limit of four, six or eight moves, real positions took the same time within the noise; depth 1 of that queen position took 0.04, 0.19 and 1.2 seconds. Six is a guess between them.

**Both capture steps gain, 2026-12-23.** In timed matches at 8 s + 0.08 on a rented server, captures in order (B3) scored +50 ± 24 Elo over 503 games, and following every capture (B4) another +73 ± 29 over 412. Both stay. The two together took 13 minutes and about $0.22.

**Each rule of the search on its own, 2026-12-23** (steps A6 and A8). Eight timed matches on a rented server in 2 hours 13 minutes, for about $1.95; none of the 11,512 games was lost on time.
- **All five rules of the search earn their place:** killer moves and history +161, late move reductions +113, null move +110, the check extension +16, principal variation search +14.
- **Both rules rejected on 2026-12-21 gain after all:** principal variation search at the root +12, aspiration windows +31. The aspiration windows were written anew, and the search has been repaired since. They go in with step C7, tested together, as each was only tested alone.
- **Overflow checks stay for now:** without them Calvin did not gain 10 Elo (-7 ± 12).

**Two rules at the root, 2026-12-22** (step C7). **They gain 33 ± 19 Elo** over 906 games. Later moves at the root are first only asked whether they beat the best, and from depth five the score is first looked for within 40 units of the last one.
- `bench` went from 2,959,227 to 2,689,796 positions, and takes 1.32 seconds where it took 1.46. Over the 79 positions of step B3, to depth 9, the total time fell by 3% and the typical position's by 2%, so the match may be a close one.
- A test expects the score in eleven wrong or right places and finds the same one each time.

**A quicker search of captures, 2026-12-22** (step B5). **It gains 37 ± 20 Elo** over 678 games. Where the depth has run out, only captures and promotions are generated, nothing is generated when leaving things as they are is already good enough, and results are kept in the table.
- **`bench` takes a third less time**, 0.84 seconds where it took 1.28, and went from 2,689,796 to 2,527,886 positions. Over the 79 positions of step B3, to depth 9, the total time fell by 25% and the typical position's by 22%.
- **Most of it comes from not generating every move.** Without the table `bench` takes 0.93 seconds, against 0.89 with it in the same runs.
- **Stalemate is no longer noticed there**, which the plan asked for. A position without moves is noticed one move before the depth runs out, as before.
- **Tried and left out:** keeping also the positions where leaving things as they are was enough. It saved nothing.
- **To watch:** results of depth zero replace deeper ones left over from earlier moves of the game. The match will tell whether that hurts.

**Evaluations in the table do not pay yet, 2026-12-22** (step C1). Three versions that make the same choices, 2,527,886 positions in `bench`, best of ten runs:

| Version | `bench` |
|---|---|
| Evaluating only where captures are tried, as now | 0.902 s |
| Also in the main search, not kept | 0.923 s |
| Also in the main search, and kept in the table | 0.945 s |

- **Kira is too quick for it.** The table saved 4% of 2.1 million evaluations, and looking after them cost more than that.
- **Evaluating in the main search costs about 2%.** Nothing uses it yet, so it goes in with C2, which has to win that back.
- The version with the table works and is tested. It is on the branch `keep-evaluations` (`2050faf`), for when a larger network makes evaluations dear.

**Positions far ahead are passed over, 2026-12-22** (step C2, with C1 inside). **It gains 142 ± 37 Elo** over 232 games at 8 s + 0.08. With at most six plies left, a position whose evaluation is far enough above the target is not searched.
- **The margin was chosen by measuring four.** For every sixteenth position passed over in `bench`, the search it saves was done after all, to see whether the score would have fallen short of the target:

| Margin for each ply, in Kira's units | `bench` | Time | Wrongly passed over |
|---|---|---|---|
| None (B5) | 2,527,886 | 0.90 s | |
| 50 | 1,691,673 | 0.52 s | 16 of 14,195 |
| **75** | **1,415,176** | **0.45 s** | **2 of 12,144** |
| 100 | 1,907,660 | 0.61 s | 3 of 10,892 |
| 150 | 1,976,126 | 0.65 s | 1 of 8,936 |

- **`bench` is only a few positions,** so its exact order means little: 75 searching less than 50 is partly luck. Over the 79 positions of step B3, to depth 9, a margin of 75 took 58% less time in total than B5, and 47% less for the typical position; 100 took 29% more in total than 50.
- **How many plies may be left hardly matters:** four, six and nine gave nearly the same counts.
- The check only says what the rest of the search, with the same rules, would have answered; it does not prove a position was judged rightly.

**Not passed: keeping time back for the moves still expected, 2026-12-23** (step A5, second try). Over 20,000 games at 10 s without increment, bounds [-5, 0], it came out at -3.6 ± 3.4 Elo: neither accepted nor rejected.
- Neither side lost a game on time, so again the match shows only the cost, not what the change is for: long games against a slow connection.
- It stays out of the release. Whether a few Elo are worth never running out of time on Lichess is for David to decide.

**The new version against 0.3.0, 2026-12-23.** The version after step C2 won 256, lost 6 and drew 38 of 300 games at 30 s + 0.3, none lost on time: +417 ± 56 Elo (`results/c2-against-release-030.txt`). Against other engines the gain will be smaller; the game review measures that.

**The game review of the new version, 2026-12-23** (step B6). 700 games against the seven outside engines, judged by Stockfish: **about 2750 ± 34 on the CCRL Blitz scale**, where 0.3.0 was about 2500, by our own estimate. About $2.40 of server time; no game lost on time. Everything is in `results/game-review-2026-12-23/`.
- **The audit's judgement held.** It expected fewer blunders of the kinds step B was about: combinations went from 23 to 4, hanging material from 21 to 12, and those Calvin did not see from 256 to 98. In all there were 249, where there were 487. The review does not say which step did it.
- **What is left is mostly judgement:** 232 of the 249 lose no material within ten plies. The network is the same, and its sense of a middlegame advantage is as flat as before. That is step D's work.
- **A false alarm:** the job counted six illegal moves against Lynx 0.13.0. They were warnings about faulty lines in Lynx's own analysis, and are no longer counted.

**A gap in the tests that a version number showed, 2026-12-23.** With nothing changed but the version, `calvin-core`'s coverage on Linux fell from 99.70% to 99.52%, and the check stopped the release. Measured with three version numbers: `Key::recurring` was run only by the tests of `calvin-search`, and whether the coverage tool counts lines run from another crate hangs on names made from the version. It now has a test in its own crate, and all three versions give the same figure.

**The issues brought up to date, 2026-12-23.** All eight were compared with the code and the results. 7 and 8 are closed: every rule of the 0.3.0 search passed a timed match of its own, and the last profile is flat. 5 waits for 6, and 6, the move to OpenBench, is not started. The closed ones now say which commit fixed them and what was measured.

**A trainer for more data, 2026-12-23** (step D1). It splits a batch into 32 parts instead of six, shares the adding up too, and reads positions from disk in pieces, so the data need not fit in memory. `rayon` shares the work between the processors (decision 49). About twice as fast on this computer with the AVX2 build, and as good at learning; the numbers are in `PERFORMANCE.md`.
- **The same data gives a different network than before,** as the plan said it would, this once. Rounds up to 20 can be repeated only with 0.4.0 or older.
- **The training loss now means something else:** it is measured just before the network learns from each position, not after the epoch, which saves going through everything twice. It is a little higher for that. The loss on positions kept aside, which decides, is measured as before.
- **At most 2 million positions are kept aside** by `kira-train`, however many there are.

**Training on everything, 2026-12-23** (step D2). `levy learn` no longer looks back four rounds but trains on every round from 21 on, the first that the fixed search will play (`--since` chooses another). Rounds 1 to 20 are left out: their games were played by the faulty search. Data stays out of the repository, since 100 million positions are 3.2 GB; the seed, the network, the source and now a fingerprint of the file are in each result, so anyone can make it again and check.

**How long to think in training games, 2026-12-23** (step D3). Three sets of games that cost the same, at 2,000, 5,000 and 10,000 positions a move; two networks from each; 13 matches of 8,000 games. 2,000 won clearly, because it gives the most positions. With equally many positions the longer thought was better, by about 14 and 30 Elo, so quality does count, only not at 2.5 and 5 times the price. The 27 million positions of the 2,000 set, the first made with the fixed search in this number, gave a network 74 Elo better than kira-15 at a fixed number of positions a move. Numbers: `results/positions-a-move-2026-12-23/`.

**107 million positions, 2026-12-23** (step D3). The network from the small test beat kira-15 on the clock, so it played three new sets of games, and two networks were trained on those and the first set. Both beat it by almost 100 Elo at a fixed number of positions a move, and the better one by 106 ± 33 on the clock. More positions and a better player making them came together, so this does not show which of the two did it. That the two networks came out 3 Elo apart, where the small test saw up to 27, suggests that luck in training matters less with more data, but two are too few to be sure. Numbers: `results/hundred-million-positions-2026-12-23/`.

**kira-16 and kira-17, 2026-12-23.** The network from 27 million positions is kira-16, because it won its match and played most of the games that kira-17 learned from; kira-17 is built in. Two numbers go with a network and were found again.
- **Piece values:** pawn 1.00, knight 3.36, bishop 3.75, rook 5.11, queen 8.62; a pawn is 96 units, where it was 84. The queen lost most, from 10.00. `bench` changes by 404 positions in 1.57 million.
- **100 centipawns** are 118 units, where they were 111. Only what is shown changes.
- **kira-17 and the other network of its run are close to equal.** Against kira-16 it was 3 Elo ahead, against each other 12 ± 11 behind. The choice between them was a toss-up, and either would have done.

**Release 0.5.0, 2026-12-23.** kira-17 built in, with the search of 0.4.0. About **2950 ± 45 on the CCRL Blitz scale**, where 0.4.0 was 2750, by our own estimate; +177 ± 37 over 0.4.0 itself. About $2.90 of server time. Everything is in `results/kira-17-checks-2026-12-23/` and `results/game-review-calvin-0.5.0-2026-12-23/`.
- **Half as many blunders, at the same depth:** 129, where there were 249. More data and a better player making it improved its judgement, as step D expected.
- **It no longer judges the opponent's passed pawns too kindly.** Its sense of a large middlegame advantage is as flat as before, so more data alone does not cure that.
- **The new piece values did not show themselves better:** -7 ± 9 against those of kira-15. They stay by the rule, and the way they are read out deserves another look.
- **The outside opponents have become too weak:** the next review needs some rated 2800 to 3200.

**Chess960, 2026-12-23.** A fun distraction from the plan (David), on a branch of its own. A castling right now says which rook it needs; everything else already worked from any position.
- **Normal chess does not change:** `bench` is the same 1567227.
- **Checked** against four published sets of move counts, against the slow second generator from shuffled starts, and once by hand against python-chess: the same legal moves in 112,624 positions of games from all 960 starts, 2,594 of them with castling.
- **Two traps.** The king may castle to the square next to it, where it could also step, so the table and the text of a move must tell the two apart. And a rook that leaves to castle may have been the king's only shelter.
- **Chess960 in Arena is not solved.** Arena writes castling as `O-O`, which UCI does not know and Calvin now reads (found by David the same evening). How it wants an engine to write castling is still open; set aside by David. What is known is in `docs/quirks.md`.
- **Kira has never seen such a game.** How well Calvin plays Chess960 has not been measured. The training records do not say which rook a right needs, so games from shuffled starts would need that first.

**Three more search rules, 2026-12-24** (steps C3 to C5). Passing the turn only when the evaluation is at the target (+47 ± 17), reducing late moves by a formula (+21 ± 11), and holding moves tried in vain against them (+14 ± 9) each passed on the clock against the build before it. Letting history steer the reductions did not: +4 ± 5 after all 10,000 games, so it is left out. `results/search-matches-2026-12-23/`.
- **`bench`** went from 1567227 to 1067830.
- **Early scores mislead both ways.** The fourth change stood at -11 Elo after 830 games and +6 after 2,900.

**OpenBench plays, 2026-12-24** (step F1). The server is up and two PCs at home work for it. Its first match repeated a known result, kira-17 against kira-15, and agreed with it. `docs/openbench.md`.

**Wider, but not bolder, 2026-12-24** (steps D5 and E1). Four networks from the same 107 million positions: the lessons of kira-17 and bolder ones, each with 64 and 128 hidden numbers. Twice the width gained 43 ± 16 Elo on the clock, though it is about 15% slower. The bolder lessons (a quarter search score, no fade) lost at both widths, by 42 and 73 Elo at a fixed number of positions a move. They did make Kira's scores larger, but nearly everywhere alike. The breakdown by kind of position had suggested them; it describes a network and does not say which is stronger. `results/lessons-and-width-2026-12-23/`.

**kira-18, 2026-12-24.** The wide network with the old lessons is built in, behind the search of steps C3 to C5. Its match was played with the search of 0.5.1, where it gained 43 ± 16 Elo.
- **Piece values** hardly moved: pawn 1.00, knight 3.32, bishop 3.70, rook 5.05, queen 8.35; a pawn is 97 units. So they got no match of their own (step B1).
- **100 centipawns** are 126 units, where they were 118. Found from kira-18 against itself, both sides counted. That is simpler than a match against a near equal, whose two sides had to be averaged.
- **A program knows one width.** Calvin no longer reads kira-1 to kira-17, nor does `levy networks` or `kira-datagen`. To use an old network, build the commit that had it.

**The round after kira-18, 2026-12-24** (steps D3 and E1). kira-18 played 2.56 million games, 216 million positions. Two networks learned from them. On the clock against kira-18, the one of 128 hidden numbers gained 80 ± 21 Elo and the one of 256 gained 91 ± 23; the larger then beat the smaller by 15 ± 9. So the games of a stronger player gave most of it, and the width a little more. `results/kira-19-2026-12-24/`.

**kira-19, 2026-12-24.** The network of 256 hidden numbers is built in.
- **Piece values:** pawn 1.00, knight 3.31, bishop 3.66, rook 4.87, queen 7.70; a pawn is 105 units. The queen moved most, from 8.35. `bench` counts the same with the old values and the new, so the search made the same choices in all 24 positions, and the new values got no match of their own (step B1).
- **100 centipawns** are 138 units, where they were 126. Found from 3,200 games of kira-19 against itself.
- **Two limits of the trainer's tests are wider:** rounding a network of random weights moves an evaluation a little more with twice the numbers, and a training run on a few thousand positions learns a little less.
- **Calvin no longer reads kira-18,** which has another width.

**Three search rules together, 2026-12-24** (steps C8, C9 and C11). Each passed on OpenBench with kira-18, on top of those before it: leaving out hopeless quiet moves +62 ± 16 Elo in 860 games, looking less far where no move is remembered +23 ± 10 in 2,210, and leaving out moves that lose material +29 ± 11 in 1,796. With kira-19 all three together beat the search without them by 100 ± 20 Elo in 570 games (216 won, 298 drawn, 56 lost; 8 s + 0.08 s, SPRT [0, 5]; no crashes, no losses on time). So they gain about as much with the new network as they did one by one with the old.
- **A limit measured with 64 hidden numbers was too small for 256.** The test of one learning round failed when C11 changed its games. Rounding alone gives up to 18.6 where the limit was 12; it is now 25.

**Release 0.6.0, 2026-12-25.** kira-19 and six new search rules. About **3235 ± 23 on the CCRL Blitz scale**, where 0.5.0 was 2950, by our own estimate, from 600 games against engines of three other authors. About $2.50 of server time. Everything is in `results/game-review-calvin-0.6.0-2026-12-25/`.
- **Five ply deeper** in the middlegame at the same time control, and a third fewer blunders there per move, against stronger opponents. Its endgame blunders did not become fewer, and a quarter of all its blunders are now king moves.
- **A measure that misleads against strong opponents:** the average centipawn loss rose from 13 to 17, though it fell for every kind of position from -3 to +10. Lost positions, where a step towards mate counts as thousands, make up the difference.
- **Lynx 1.5.0 never played:** some of its 30 copies did not start, twice. It is off the list.
- **Not measured:** 0.6.0 against 0.5.0 itself.

**The first tuning of the search, 2026-12-26** (step C6). OpenBench's tuner played 40,040 games of Calvin against itself at 8 s + 0.08 on a rented server, in 9 h 12 min for about $8. Rounded, the numbers it found beat 0.6.0 by **28 ± 11 Elo** in 1,870 games (514 won, 991 drawn, 365 lost; pairs 28, 200, 370, 269, 68; 8 s + 0.08, SPRT [0, 5] accepted; half an hour of server time). No crashes, no losses on time in either.

| Number | Before | Found | Used |
|---|---|---|---|
| `near` | 40 | 24.09 | 24 |
| `far_ahead` | 75 | 62.04 | 62 |
| `far_behind` | 100 | 41.05 | 41 |
| `late_moves` | 4 | 7.70 | 8 |
| `capture_loss` | 100 | 67.34 | 67 |
| `quiet_loss` | 50 | 40.74 | 41 |
| `late_less` | 200 | 194.32 | 194 |
| `late_growth` | 200 | 222.79 | 223 |
| `lesson` | 16 | 15.48 | 15 |

- **What changed most:** quiet moves are given up at less than half the distance below the target, but more of the others are asked near the end of the depth.
- **Four tests knew the old numbers by heart** and failed. They read them from the table now, so that the next tuning does not break them.
- **Which of the nine made the gain was not measured.** A match stopped early by its own success also tends to flatter the winner a little.

**Whether the position is improving, 2026-12-26** (step C10). All three uses at once **lost: -5 ± 6 Elo** against the tuned search in 6,820 games (1,536 won, 3,643 drawn, 1,641 lost; pairs 182, 853, 1,429, 780, 166; 8 s + 0.08, SPRT [0, 5] rejected; no crashes, no losses on time; about an hour of server time). A position improving was passed over 40 units sooner; one that was not got half as many quiet moves near the end of the depth, and half a ply less for late moves.
- **The rule lost, not its code:** with the three amounts at nothing, the bench is that of the search without it, to the position.
- **A likely reason, not shown:** the nine numbers were tuned the day before without this rule. It mostly leaves out more on top of them, and they were already where leaving out more had stopped winning.

**Calvin in a browser, 2026-12-26.** Compiled to WebAssembly as an ordinary program that reads and writes text (WASI), Calvin needed no change: its bench is 493,451 positions there too. Speed on the development PC, running in Node:

| Build | Positions a second |
|---|---|
| The normal program | 1.35 to 1.47 million |
| WebAssembly with vector instructions | 1.07 to 1.12 million |
| WebAssembly without | 0.58 to 0.60 million |

The program is 1.4 MB, or 0.4 MB compressed as servers send it. Played by hand in the built-in browser, both ways of using the page work: moves by click and drag, promotion, taking back, both colours, pausing, a phone's width, dark mode, and a game of Calvin against itself to its end. The page's script has no automatic tests yet; what it is told by `calvin-web` does.

**Improving, one use at a time and then the two that won, 2026-12-26 and 27** (step C10). All against the tuned search, on OpenBench at 8 s + 0.08, SPRT [0, 5], with no crashes and no losses on time:

| What asks whether the position is improving | Games | Won, drawn, lost | Pairs (0, ½, 1, 1½, 2 points) | Elo | Result |
|---|---|---|---|---|---|
| Passing over a position that is far ahead: 40 units sooner if so | 12,648 | 2,998, 6,848, 2,802 | 301, 1,468, 2,596, 1,652, 307 | +5.4 ± 4.0 | accepted |
| Late moves: a quarter of a ply less if not | 11,646 | 2,766, 6,309, 2,571 | 285, 1,327, 2,410, 1,510, 291 | +5.8 ± 4.2 | accepted |
| Quiet moves near the end of the depth: fewer if not | 24,650 | 5,743, 13,222, 5,685 | 613, 2,940, 5,178, 2,969, 627 | +0.8 ± 2.9 | undecided so far |
| **The first two together** | **31,962** | **7,349, 17,548, 7,065** | **678, 3,843, 6,748, 3,941, 771** | **+3.1 ± 2.5** | **accepted, kept** |

- **The two gains do not add up.** Together they measure no more than either alone, though the margins are too wide to say how much is lost. A match that ends when it succeeds also flatters the winner, and the longest match here is the one to trust: about 3 Elo.
- **The third use is left out of the code.** With it switched off, the bench is that of the build that won, 466,722.
- **Splitting the rule up was worth it.** All three at once had lost. The late-move share was also halved, from half a ply, so what the third use alone cost is not shown.
- **Cost:** two servers of about 5 hours 40 minutes each, at most $5.17 each, and $0.86 for one that waited in vain for its password.

**Quiet moves ordered by the moves before them, first try, 2026-12-27** (step C12, branch `test-c12`, commit 110329b). Two more counts for every quiet move, how it did after the opponent's last move and after our own move before that, each added to the general count at full weight. Against `main` (c1125d3) on OpenBench at 8 s + 0.08, SPRT [0, 5]: **undecided, about +0.7 ± 2.5 Elo** after 31,544 games (7,142 won, 17,328 drawn, 7,074 lost; pairs 746, 3,761, 6,689, 3,838, 742; LLR -1.77), with no crashes and no losses on time. **Not kept as written.**
- **Measured before the match:** to depth 10 on 160 positions from our own games it needed 2.3 ± 4.3% fewer positions, so no clear saving, and each position took about 3% longer.
- **Not yet known** is what holds it back. To be looked at: the weights, since the two new counts can outweigh the general one two to one; the speed; the new table starting empty at every move; and the limits on late moves, tuned for the old order.
- **Cost:** one server for 5 hours 39 minutes, at most $5.17.

**What holds continuation history back, 2026-12-27** (step C12). Measured on the development PC with an experimental build; no matches. "Fewer" is positions needed to reach depth 10, the average of the ratios, with 95% margins.

| What was changed | 400 single positions | 120 games of the bot, 20 positions in turn |
|---|---|---|
| Both new counts at 50% | 1.7 ± 3.2% fewer | |
| At 100%, as in the match | 2.8 ± 3.1% fewer | |
| At 200% | 2.9 ± 2.7% fewer | |
| Answers alone, at 100% | 2.0 ± 3.0% fewer | |
| Sequels alone, at 100% | 0.4 ± 2.6% more | |
| No new counts, the old ones kept between moves | | 3.1 ± 1.9% fewer |
| At 100%, the new counts kept, the old ones not | | 4.6 ± 2.1% fewer |
| At 50%, all kept, moves sorted late | | 5.2 ± 2.0% fewer |
| No new counts, moves sorted late | 0.5 ± 2.3% more | 1.1 ± 1.9% fewer |

- **The weights are not the reason.** None stands out from the others.
- **The speed is.** With the new counts kept up but not used, the search visits the same positions about 4 to 5% more slowly (3.7 ± 3.7% by processor time; 5% by the clock), which takes back what the better order gives.
- **The counts we already have are thrown away after every move.** Keeping them saves about as much as the new table does, at no cost in speed. This helps with or without C12.
- **Sorting late** means sorting the other moves only once the remembered one has not ended the search. It seems to win back some speed, but the margins (about 4%) are too wide to say how much.

**Keeping the counts of good moves between moves, 2026-12-27** (branch `keep-counts`). The counts by which captures and other quiet moves are ordered now last for a game, and are forgotten at a new game or with a new network. Measured on 280 whole games of the bot, each of its positions in turn to depth 9 with a 16 MB table; change in positions needed against `main` (c1125d3), with 95% margins:

| | Plies 16-55 | 56-95 | 96-159 | Whole games |
|---|---|---|---|---|
| Kept in full | -2.7 ± 1.2% | +0.6 ± 2.4% | +4.1 ± 5.2% | +0.6 ± 1.8% |
| Halved before every search | -3.2 ± 1.3% | -1.6 ± 1.8% | -1.0 ± 5.2% | **-2.5 ± 1.8%** |

- **Halved is what was written.** Kept in full, the saving of 3.1% measured before does not last: that covered only plies 16 to 55, and later in a game it is gone.
- **No match for this alone.** A saving this small would be worth perhaps 2 or 3 Elo, which is an estimate, and near the least that a match of one evening can show.
- `bench` is unchanged at 466,722, because it starts every search without experience.

**Putting the moves in order later, 2026-12-27** (branch `keep-counts`, on top of the entry before). The remembered move is searched alone, and the others are put in order only if it has not ended the search.

- **Speed: 2.7 ± 0.5% faster**, in processor cycles for 200,000 positions from each of 50 positions, the best of four runs. A copy of the same build came out at +0.1 ± 0.4%, and `main` (c1125d3) at 0.0 ± 0.4%, so keeping the counts costs no speed.
- **Positions needed: no change.** On the same 280 whole games to depth 9, both changes together need 2.5 ± 1.6% fewer than `main`, and the kept counts alone 2.5 ± 1.8%. The order can differ a little, because the others are now ordered by what the first move's search has taught.
- **Cycles are a better measure of speed than the clock or processor time**, whose margins were about 4% for the same question.
- Both go to a match together, against `main`. `bench` is 465,706.

**Kept counts and late sorting: passed, 2026-12-27** (branch `keep-counts`, commit 2657956, against `main` at c1125d3). On OpenBench at 8 s + 0.08, SPRT [0, 5]: **+18.7 ± 8.6 Elo in 2,806 games** (720 won, 1,517 drawn, 569 lost; pairs 50, 312, 573, 373, 95; LLR 2.96), with no crashes and no losses on time.

- **More than expected.** About 5% less time to the same depth was thought to be worth 3 to 5 Elo. A test that stops as soon as it is sure tends to overstate the gain, so the true one is probably smaller. Why it would still be more than the saving explains is not known; the savings were measured at depth 9 and with a 16 MB table, and games on the clock go deeper.
- **Cost:** one server for about an hour, at most $1.72. It was deleted by hand when the match ended, because it had gone on to older tests of lower priority.

**History pruning: failed, 2026-12-28** (step C13, branch `history-pruning`, commit 47c54c9, against `main` at 6cbd57f). With at most six plies left, a quiet move was left out if its history was below nothing by more than 25 for each ply. On OpenBench at 8 s + 0.08, SPRT [0, 5]: **-48 ± 14 Elo in 998 games** (166 won, 529 drawn, 303 lost; pairs 39, 169, 193, 86, 12; LLR -2.98). **Not kept.**

- **The signs before the match misled.** Quiet moves with a poor history beat the target only 0.2 to 1.3% of the time and took half of the positions, and leaving them out saved about 5%. But one failed try at depth two already costs a move 60, so the limit banned moves for a single failure.
- **Looser limits do not help either.** In local games at 20,000 positions a move, 400 each: 100 for each ply -7 ± 25, 300 -10 ± 22, 700 +4 ± 14.
- **The rule from now on:** a few hundred local games before a match is paid for. They cost nothing and show a loss of this size in minutes.
- **The forced-checkmate test:** one of about 450 checkmates needs three extra plies already on `main`, where the test allows two. Its usual positions do not include that one, so the test passes; David has approved three if it is ever needed.
- **Cost:** one server for 12 minutes, $0.86.

**Singular extensions with multi-cut, written 2026-12-28** (step C13, branch `singular`). Before the remembered move is searched, a search about half as deep asks whether any other move comes near its remembered score. If none does, the move is searched a ply deeper; if one does and that is enough for beta, the position is done.

Local games against `main` (6cbd57f) at 40,000 positions a move, 16 MB, with 95% margins. "Margin" is in sixteenths of the network's units for each ply left:

| Margin | Least depth | Elo | Games |
|---|---|---|---|
| 64 | 8 | -16 ± 24 | 400 |
| 32 | 8 | +5 ± 24 | 400 |
| 32 | 6 | +19 ± 24, then +27 ± 18 | 400, 800 |
| 32 | 5 | +37 ± 18, then +9 ± 19 | 800, 600 |
| 16 | 6 | +34 ± 19 | 800 |
| 16 | 5 | +33 ± 19 | 600 |
| **16** | **4** | **+43 ± 21** | 600 |

- **Chosen:** margin 16 from depth 4, the most active setting and the best so far. The settings are too close to rank, and tuning is to find the best.
- **It reaches a given depth later:** about 90 ± 28% more positions for depth 10 over 18 whole games. The nominal depth now means less, because the important lines are searched further.
- **Speed:** 1.5 ± 1.3% slower for each position, in processor cycles.
- **On the clock: passed, 2026-12-28.** On OpenBench at 8 s + 0.08, SPRT [0, 5], against `main` at 6cbd57f: **+7.4 ± 4.9 Elo in 8,594 games** (2,066 won, 4,644 drawn, 1,884 lost; pairs 193, 981, 1800, 1097, 226; LLR 3.07). No crashes, no losses on time. **Kept.**
- **Much less than the local games said** (+43 ± 21). Part of that is choosing the best of several close settings, which flatters the winner. The rest may be the clock itself, or the number of positions a move; not looked into yet. Local games at fixed positions sort out settings and catch bad losses; they do not measure a gain.
- **Cost:** one server for 1 h 20 min, billed as two hours, $1.72.

**Clock rules that listen to the search, written 2026-12-29** (step C14, branch `clock`, on top of singular extensions). Three rules: a new guess of how long the next depth takes; more time when the best move is new and less the longer it has held; more time when the score has fallen over the last two depths.

What was measured first, in positions from the bot's own games:

- **The next depth takes 1.5 times as long as the last** in half of the cases, up to 2.4 times in three quarters, and up to 4.3 times in nine tenths (923 steps, with singular extensions). The old guess of five times was from before pruning.
- **A settled move is seldom changed.** Between 100,000 and 600,000 positions the best move changed in 50% of cases when it had held for at most one more depth, in about a third after four to seven, in 23% after eight or nine, and in 4% after twelve or more (741 positions).
- **A fall of the score** also makes a change likelier: 26 to 34%, against 12 to 17% after a rise.

Local games, with 95% margins. "New" is the percentage of its share a move gets when the best move is new; it falls by 8 for each depth the move holds:

| Time | Guess | New | Falling score | Elo | Games |
|---|---|---|---|---|---|
| 3 s + 0.03 | 2 | always 100 | no | -19 ± 23 | 400 |
| 3 s + 0.03 | 2 | 160 | no | +1 ± 23 | 400 |
| 3 s + 0.03 | 2 | 160 | yes | +10 ± 23, then +3 ± 23 | 400, 400 |
| 3 s + 0.03 | 5 | 160 | yes | -6 ± 22 | 400 |
| 3 s + 0.03 | 3 | 140 | yes | +16 ± 19 | 400 |
| 8 s + 0.08 | 3 | 160 | yes | +8 ± 12 | 1,200 |
| **8 s + 0.08** | **3** | **140** | **yes** | **+19 ± 12** | 1,200 |

The first three rows, up to the first number of the third, are against `main` at 6cbd57f, the rest against the same version with singular extensions.

- **The better guess alone does not help**, and may hurt: the old one also saved time by stopping early. How much time is spent in all seems to matter as much as where.
- **Nothing was lost on time** and nothing crashed in the 4,800 games.
- **Chosen:** a guess of 3 and 140 for a new move. It was the best in both runs, so its number is flattered; a match decides. The rules were not tried one at a time at the usual time control.
- **Matched on OpenBench the same day: passed**, +18 ± 8 in 2,694 games against `main` at e2d8f88 (618 won, 1,599 drawn, 477 lost; pairs 42, 257, 626, 362, 60; LLR 3.00), with no losses on time or crashes. A test that ends early flatters the number a little. This time the local games on the clock told the truth: +19 there.

**Two older matches, ended in the night to 2026-12-28 and not recorded then:**

- **Quiet moves ordered by the moves before them** (step C12, branch `test-c12`): failed, +0.4 ± 2.3 in 38,474 games (pairs 902, 4,635, 8,112, 4,691, 897; LLR -2.97).
- **Fewer quiet moves when the position is not improving** (step C10, branch `test-c10-moves`): passed, +2.7 ± 2.2 in 44,082 games (pairs 1,087, 5,163, 9,233, 5,431, 1,127; LLR 2.97). Its base is older than the tuned counts, singular extensions and the clock rules, so it needs a new match before it is kept.

**Without the check extension and without killer moves, tried 2026-12-30** (step C16). Local games against `main` at c841cfd, with 95% margins, nothing lost on time and no crashes:

| Left out | Time | Pairs (0, ½, 1, 1½, 2) | Elo | Games |
|---|---|---|---|---|
| Killer moves | 8 s + 0.08 | 44, 160, 272, 112, 12 | -33 ± 12 | 1,200 |
| Check extension | 8 s + 0.08 | 15, 110, 271, 164, 40 | +30 ± 12 | 1,200 |
| Check extension | 20 s + 0.2 | 10, 89, 238, 141, 22 | +26 ± 13 | 1,000 |

- **Killer moves stay.**
- **The check extension now seems to cost strength** (branch `no-check-extension`). On 2026-12-23 it was worth +16. A likely reason is that singular extensions now choose better what to look at more deeply; that was not tested. The slower games were played to see whether the gain goes away with more time; it did not.
- **Matched on OpenBench the same day: passed**, +48 ± 14 in 1,024 games against `main` at c841cfd (289 won, 587 drawn, 148 lost; pairs 8, 92, 209, 157, 46; 8 s + 0.08, SPRT [0, 5], LLR 2.95), with no losses on time or crashes. A test that ends this early flatters the number; the local games at +30 and +26 are the better guess. **The check extension goes.**
- **Checkmates:** both tests over several hundred forced checkmates pass as they are. One single position, a checkmate in three found on 2026-12-21, now needs three plies more than its length instead of two. David approved three for that test.

**Fewer quiet moves when not improving: failed, 2026-12-30** (step C10, branch `fewer-quiet`, commit 714ee92, against `main` at c841cfd). Near the end of the depth, a position that is not improving asked half as many quiet moves. On OpenBench at 8 s + 0.08, SPRT [0, 5]: **-0.8 ± 3.1 Elo in 19,364 games** (4,178 won, 10,966 drawn, 4,220 lost; pairs 418, 2,286, 4,299, 2,278, 401; LLR -2.95), with no losses on time or crashes. **Not kept.**

- **It had passed on an older search** (+2.7 ± 2.2). Either that was luck, or the tuned counts and singular extensions since then left it nothing to gain; the two matches cannot tell which.
- **Local games before it** at 8 s + 0.08, against the same build with the rule off: half as many moves -9 ± 40 (120 games), then -1 ± 18 (600); 70% as many +41 ± 33 (120), then -6 ± 18 (600). They could only rule out a bad loss.
- **Two of those games were lost on time**, by 10 and 24 ms, both by the version without the rule, back to back, while the full checks ran on the same computer. None of the 5,600 local games since, without such a load, was. Overload is the likely cause, not proved.
- **Cost:** one server for 1 h 46 min, billed as two hours, about $1.72; it also was to play the match of step C16, which had already ended.

**All six improvements since 0.6.0 together, 2026-12-30.** `main` at ca5f449 against 0.6.0, both built the same way, 8 s + 0.08, on David's computer: **+99 ± 15 Elo in 1,000 games** (384 won, 510 drawn, 106 lost; pairs 7, 47, 179, 195, 72), with no losses on time or crashes.

- **The number of games was fixed beforehand,** so ending early does not flatter it. The six matches add up to +123 ± 22, and several of those did end early.
- **It is a gain against Calvin itself.** Against other engines it may well be smaller (decision 42).
