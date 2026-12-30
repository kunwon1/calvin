# Calvin — project plan

*Rewritten 2026-12-21 after the audit of that day (`reports/2026-12-21/audit.md`; the full record, with the evidence behind each step, is `reports/2026-12-21/audit-session.md`). This file is the order of work. What was done is in [`docs/journal.md`](docs/journal.md), what was decided in [`docs/decisions.md`](docs/decisions.md), the rules in [`docs/standards.md`](docs/standards.md), and the machines, servers and Lichess bot in [`docs/operations.md`](docs/operations.md). Section 7 says where each part of the old plan went.*

## 1. Summary

Calvin is a chess engine written from scratch in Rust: an alpha-beta search with a small neural network (NNUE) for evaluation. It is given the rules of chess and nothing else. Everything it knows about what makes a position good, it learns by playing itself.

| Name | What it is | Status |
|---|---|---|
| **Calvin** | The engine: rules, move generation, search, clock, UCI | Released, 0.6.0 (2026-12-25), about 3235 on the CCRL Blitz scale by our own estimate |
| **Kira** | The learned evaluation: network, inference, self-play generator, trainer | In use; kira-19 is built in |
| **Levy** | The testing harness: runs matches through a trusted outside runner | Runs learning rounds, network matches and build-against-build matches |
| **Milton** | Self-generated endgame tablebases | Parked (decision 51), with a tentative plan in section 5 |
| **Scruffles** | Reserved for the next thing that needs a name | Unassigned |

Five standing principles govern every choice.

1. **Zero knowledge.** No hand-written evaluation, ever. The rules are built in; everything else is learned from Calvin's own games, including any piece values the search uses (`docs/standards.md`, section 4; decision 47).
2. **Clean-room discipline, held as an internal standard.** No chess code or chess data from elsewhere, and other engines' source is not read (section 5; decision 50). Not claimed publicly.
3. **Exemplar Rust.** Safe and standards-compliant; a deviation only where there is no alternative, each one registered (section 6).
4. **Testing is first-class.** Tests with every change, enforced by CI and git hooks; every change to strength decided by a match (sections 7 and 8).
5. **Community trust is a top priority.** Trusted tools, standard settings, everything published, AI assistance stated up front (section 9).

Where correctness and speed conflict, correctness wins and the cost is measured and written down.

## 2. Goal

The stretch goal is to score 60% against Stockfish at full strength. That is about 70 Elo above the strongest engine in the world, which has a volunteer network of thousands of cores, and it is very probably out of reach. The rungs on the way are the real plan. The figures are estimates from how comparable engines have progressed.

| Rung | Roughly | Outlook |
|---|---|---|
| Beats every human | ~2900+ | Reachable on one desktop |
| Solid NNUE engine | ~3300–3400 on the CCRL list | Reachable with patience; steps A to E aim here |
| Top 30 | ~3500+ | Bound by compute; an engine built on the same principle stands near the top of this range |
| Top 10 | Within ~50 Elo of Stockfish | Years, and far more cores |
| 60% against Stockfish | +70 | Needs something Stockfish is not doing |

Major milestones 1 (plays a whole game in real chess software) and 2 (beats David) were met on 2026-12-19 and 2026-12-20.

## 3. How to work through this plan

For whoever picks this up, person or agent.

- **Take the steps in order.** A step may start before the one before it is finished only where it says so. Within a step, take the items in order. Step A is the exception: its items are numbered by subject, and the table at the head of section 4 gives the order to do them in.
- **One change, one commit, one match.** A change to how Calvin plays is its own commit with its tests and its `Bench:` line (`CONTRIBUTING.md`), and it is kept only if its match says so (`docs/standards.md`, section 8).
- **Which match.**
  - A gain in the search or engine: Levy, build against build, 8 s + 0.08, one thread, Hash 16, SPRT [0, 10] (use [0, 5] once Calvin is above about 2800). Confirm anything large or risky at 40 s + 0.4.
  - A fix, a simplification or a speed-up that should lose nothing: the same, with bounds [-5, 0].
  - A new network in the same engine: a fixed number of positions a move, as now.
  - Never by hand, never on a computer that is also doing something else.
- **A bug gets an issue, then a test that fails, then the fix.**
- **Measure before believing.** Several items below are hypotheses from the audit. Each says what to measure and what to do with either answer. Do not skip the measurement because the fix looks obvious.
- **Write it down.** Results go in `results/`, a short entry in `docs/journal.md`, a technique's source in `PROVENANCE.md`, speed in `PERFORMANCE.md`, a decision by David in `docs/decisions.md`. `ARCHITECTURE.md` describes the code as it is, so it changes with the code.
- **Ask David first** before spending money, before anything that leaves the repository (a release, a download, a message), and before any change to a rule in `docs/standards.md` or a decision. Long matches run on a rented server, with his approval of the cost.
- **Mark a step done here** when its "done when" is met, with the date.

## 4. The order of work

Build steps 1 to 4 of the old plan are done, and step 5 (the search) had begun. The audit found the search's order wrong, its testing weak and the network short of data. Steps A to F replace old steps 5 and 6.

### The open issues, in the order to close them

The audit's faults are [issues](https://github.com/kunwon1/calvin/issues) on GitHub. They come first, but not all at once: some can only be closed correctly on top of others. An issue is closed by the commit that meets its "done when", never by a partial fix.

| Order | Issue | Step | Needs first | Why the order |
|---|---|---|---|---|
| 1 | 2: `bench` is too shallow | A2 | Nothing | Every later change to the search is fingerprinted by `bench`; until it is deeper, a fix to issue 1 might not even change the number |
| 2 | 3: the fuzz run repeats itself | A8 | Nothing | Independent and small |
| 3 | 8, part 1: Levy plays build against build on the clock | A3 | Issue 2, so result files can carry a `bench` number that means something | Every fix below is decided by this kind of match |
| 4 | 1: null move fails when ahead | A1 | Issues 2 and 8 part 1 | Its match must be timed and run by Levy. If A3 is delayed, the fix may be made and gated by a script kept in `results/`, and the issue stays open until Levy has repeated the match |
| 5 | 4: `score cp` is not centipawns | A4 | Issue 1, because the factor is fitted from games, and those should come from the fixed search | Adjudication in later matches depends on it |
| 6 | 8, part 2: each search step tested alone | A6 | Issues 1, 2 and 8 part 1 | Testing the steps around a broken null move would measure the fault |
| 7 | 7: profile and fix the hot path | A7 | Issue 2 (the profile is taken on `bench`) and issue 8 part 1 (speed-ups are gated on the clock); best after issue 1, so the profile is of the search as it will be | May overlap 5 and 6. Its exchange-search items are finished in B5, after the exchange search is rewritten; the issue stays open until then |
| 8 | 5: standard crates in the tooling | A9 | Nothing; leave `xtask/src/cloud/` until issue 6 has decided what survives | Between matches; touches no chess |
| 9 | 6: OpenBench, and the cloud tooling retired | F1 | Issues 2 and 8 part 1; David's answer to open question 1 | Not a fault. Up before step C6 |

So "all the issues first" is step A, with two exceptions that are deliberate: issue 7 closes in step B, and issue 6 in step F1.

### Soon, beside the steps

- **Chess960 is broken in some fundamental way** (David, 2026-12-24; not to be worked on yet). With the engine of 0.5.1 the Lichess bot lost all of its first eight games against bots in its Chess960 slot, while it won most of its normal games. The cause is not known. *When David takes it up:* first save the records of all the bot's Chess960 games, then find out from them what goes wrong. The bot stops playing Chess960 when it is switched to 0.6.0.
- **Get Calvin playing on PyChess** (pychess.org; David, 2026-12-23). *First:* find out how the site takes bot accounts, and whether the program that runs the Lichess bot can talk to it or needs changing. David makes the account and enters its key. Start with the games Calvin knows: standard chess, and Chess960. The other variants there wait for the long-term item in section 5. *Done when* Calvin has finished games there and they are archived like those on Lichess.

### Step A. Foundations

Nothing here should make Calvin much stronger. All of it has to be right before anything else is measured.

- **A1. Fix null-move pruning** ([issue 1](https://github.com/kunwon1/calvin/issues/1)). After A2 and A3 (see the table above). A test first, from the table in the issue. Then: never pass twice in a row, and do not look for repetitions across a pass. Gate on the clock with bounds [-5, 0]: the fix may well gain, but it must at least not lose, and the search around it was shaped with the fault in place. If it loses, the reduction or the conditions need tuning with it, not the fix undoing. *Done when* the test passes, Levy's timed match is recorded, and the issue is closed. **Done 2026-12-22:** +13 ± 10 over 3,210 games at 8 s + 0.08; `results/null-move-2026-12-22.txt`.
- **A2. A deeper `bench`** ([issue 2](https://github.com/kunwon1/calvin/issues/2)). More positions and a depth at which every search rule acts; about a second of searching. In a commit that changes nothing else. *Done when* a deliberate change to the two-ply reduction or to the null move's depth rule changes the number. **Done 2026-12-21:** 24 positions from our own games to depth 7, about 3 seconds; the proof is in `docs/journal.md`.
- **A3. Levy plays build against build on the clock** ([issue 8](https://github.com/kunwon1/calvin/issues/8), part 1). Two programs, time control, Hash, threads and SPRT bounds as arguments; game-pair counts kept; each build's `bench` number in the result file. *Done when* a match of 0.3.0 against 0.2.0 run this way reproduces the result in `results/search-steps-2026-12-21.txt` within its error, from one command. **Done 2026-12-22** (`levy match`): +278 ± 50, against +313 ± 50 before; `results/levy-first-match-2026-12-21.txt`.
- **A4. `score cp` in centipawns** ([issue 4](https://github.com/kunwon1/calvin/issues/4)). Convert on output only. Fit the factor from Calvin's own games, score against result, so that 100 means an even chance of winning; keep the fitting code. Then redo the scale tables of the game review in the new unit, and switch on conventional adjudication in Levy's timed matches. *Done when* the factor, its code and the redone tables are in the repository. **Done 2026-12-22:** 111 units are 100 centipawns (118 with kira-17, 126 with kira-18, 138 with kira-19); `results/centipawns-2026-12-22.txt` and `results/game-review-2026-12-21/centipawns.md`.
- **A5. The clock without increment** (`docs/operations.md`, item 21). Keep in reserve the `Move Overhead` for every move still expected, so the clock cannot fall below what the remaining moves need. A test that a long game at 10 minutes with a delay on every move does not run out; a match at a time control without increment, bounds [-5, 0]. *Done when* both pass. **First try rejected 2026-12-22:** keeping back 100 moves' worth cost 20 ± 11 Elo; `results/clock-no-increment-2026-12-22.txt`. **Second try not passed 2026-12-23:** keeping time back only for the moves still expected came out at -3.6 ± 3.4 over 20,000 games, undecided. It stays out of the release (branch `clock-expected-moves`).
- **A6. Each step of the 0.3.0 search, tested on its own** (issue 8, part 2). After A1 and A3: principal variation search, killers and history, null move, late move reductions, check extension, each against the search without it; and the two that were rejected, principal variation search at the root and aspiration windows, each alone. Keep, change or remove by result. *Done when* each has a timed result from Levy in `results/`. **Done 2026-12-23:** all seven gain, the two rejected ones included, so none is removed; `results/server-matches-2026-12-22/`. Adding the two is step C7.
- **A7. Profile, then fix the hot path** ([issue 7](https://github.com/kunwon1/calvin/issues/7)). A sampling profiler is required; change nothing on suspicion. One commit for each fix, the `Bench:` number unchanged where the search's choices are unchanged, speed before and after in `PERFORMANCE.md`. *Done when* the issue's conditions are met. May run alongside A4 to A6. **Done 2026-12-22, and the exchange search with B5 on 2026-12-23:** 76% more positions a second, +118 ± 26 Elo; `PERFORMANCE.md`, `results/profile-2026-12-22/`, `results/hot-path-2026-12-22.txt`.
- **A8. Small repairs to the checks.**
  - The weekly fuzz run takes a new seed each time and prints it ([issue 3](https://github.com/kunwon1/calvin/issues/3)). **Done 2026-12-21.**
  - The Miri job fails if it ran no tests, so that a renamed test cannot empty it. **Done 2026-12-22.**
  - The release workflow fails if the tagged commit has no `Bench:` line to check, and runs only after CI has passed on that commit. **Done 2026-12-22.**
  - Every CI job has a time limit. **Done 2026-12-22.**
  - The deviation check sees `#[cfg_attr(.., allow(..))]`. **Done 2026-12-22.**
  - Measure what overflow checks cost in the released build (old open item 5) by a timed match, and record it in `PERFORMANCE.md`. **Measured 2026-12-23:** 1 to 3% in speed, and no gain of 10 Elo without them. They stay on (decision 56).
  - *Done when* each has a test or a run that shows it.
- **A9. Tooling on standard crates** ([issue 5](https://github.com/kunwon1/calvin/issues/5)). Not in the way of the chess work; do it between matches. *Done when* the issue's list is empty. **All but the cloud tooling done 2026-12-22** (`docs/journal.md`); `xtask/src/cloud/` waits for issue 6.

*Step A is done when* A1 to A8 are. The game review that was to follow it is joined with that of B6 (decision 58). It is the first use of the measures in `docs/operations.md`, item 22. Its job and its report are ready in `results/game-review-tool/`.

### Step B. Captures and the exchange search

The audit's judgement, not yet a measurement: this is Calvin's largest weakness, and the likely source of the middlegame blunders it does not see coming. Each item is gated as a gain.

- **B1. Learned piece values** (decision 47). *Read out of Kira 2026-12-22; the search does not use them yet.* Every new network gets its own: `cargo xtask find-piece-values` shows how they moved, and a test fails until it has been run. They are tested in the same match as the network. If they moved much against each other, a second match, new values against old on the same network, says which of the two did what. Once they are tuned on matches instead, compare them with the network's each round and tune again only when the two drift apart. Two ways to get them, both from Calvin's own work: read them out of Kira (the change in evaluation when a piece is taken off a set of positions from our own games), or tune five numbers by SPSA on match results (step C6). Start with the first, which costs nothing; the second replaces it when tuning exists. The values are computed by code in the repository and are never typed in. *Done when* the values, their code and a test that they are reproduced from the network are in the repository, and `docs/standards.md`, section 4, and `PROVENANCE.md` say where they come from.
- **B2. A static exchange evaluation** (*written 2026-12-22*): who comes out ahead if both sides keep capturing on one square. Tests from our own positions, checked against playing the exchange out.
- **B3. Order captures** (**done 2026-12-23**, +50 ± 24 Elo, `results/capture-matches-2026-12-23/`): most valuable victim first, then by how often such a capture ended a search (capture history, indexed by the piece that moves, the square, and the kind of piece taken); captures that lose material by B2 after the quiet killers.
- **B4. Follow every capture at the leaves, not only recaptures on one square** (**done 2026-12-23**, +73 ± 29 Elo, same place), skipping those that lose material by B2. This replaces the rule in `ARCHITECTURE.md` and the finding in the journal for build step 2.
- **B5. Use the table in the exchange search** (**done 2026-12-23:** +37 ± 20 against C7), and stop generating every legal move there: generate captures (all moves when in check), and tell checkmate only when in check.
- **B6. Measure what it did.** After B5 and C7, run the game review against the same seven opponents and compare it with that of 0.3.0 (decision 58). *Expect* fewer blunders of the kinds "hanging material" and "combination", and fewer that Calvin did not see. If they have not fallen, say so in the journal: the audit's judgement was wrong, and the cause is to be looked for in the network (step D). **Done 2026-12-23:** all three fell (combinations 23 to 4, hanging material 21 to 12, unseen 256 to 98), and the rating is about 2750 ± 34; `results/game-review-2026-12-23/`.
- **B7. Kira's piece values against the traditional ones.** After B4: two builds that differ only in `PIECE_VALUES`, one with Kira's, one with 1-3-3-5-9 on the same scale (a pawn as Kira has it). *Measuring only:* the traditional values live in a patch beside the result, never in the engine, and are not adopted even if they win; that would be a reason to tune Kira's on our own matches (step C6). A fixed number of games, not a gate: the two differ little (mainly bishop against knight, and two minor pieces against rook and pawn), so expect to need about 35,000 games for ±3 Elo, some 7 hours and $6 on a rented server. Ask David before renting.

*Step B is done when* B1 to B5 are each kept or rejected by a match, and B6 and B7 are recorded.

### Step C. The rest of the search, in the published order

The order follows the Chess Programming Wiki's "Search Progression". Each is implemented from prose descriptions (decision 50), logged in `PROVENANCE.md`, and gated as a gain. None needs any knowledge of chess. Take them in this order, because each changes what the next is worth.

- **C1. The evaluation in the main search.** Evaluate each position once, keep it for the ply and in the table. Everything below needs it. *Measured 2026-12-22:* keeping it in the table does not pay while evaluating is so cheap (`docs/journal.md`), so it is written with C2, its first use, without the table, and gated together with it. Try the table again with a larger network (step E).
- **C2. Reverse futility pruning**: near the leaves, a position already far above the target is not searched. **Done 2026-12-23,** with C1 inside: +142 ± 37 against B5 (232 games).
- **C3. Null move, refined** (**done 2026-12-24:** +47 ± 17, `results/search-matches-2026-12-23/`): only when the evaluation is at least the target; a reduction that grows with depth.
- **C4. Late move reductions by formula** (**done 2026-12-24:** +21 ± 11, same place; less for a good history stayed undecided at +4 ± 5 after 10,000 games and is left out, to be tried again after C6): growing with depth and with how late the move is (the logarithmic form), less for moves with a good history, more outside the main line.
- **C5. History that also punishes** (**done 2026-12-24:** +14 ± 9, same place): when a quiet move ends a search, the quiet moves tried before it lose as much as it gains, with the bounded update the History Heuristic page describes.
- **C6. Tuning by SPSA** (**first tuning done 2026-12-26:** nine numbers, +28 ± 11 against 0.6.0 in 1,870 games on OpenBench; the recipe is in `docs/openbench.md`). From here on, every number in the search is a named, tunable value, and a tuning run on our own games sets them. Use OpenBench's tuning (step F1) if it is up; otherwise a small tuner in tooling. Tune after C5 and again at the end of the step.
- **C7. Aspiration windows, and principal variation search at the root** (**done 2026-12-23:** +33 ± 19 against B4). Taken first (decision 59). A6 showed that each gains alone. Put both in, and test them together against neither.
- **C8. Late move pruning and futility pruning** (**done 2026-12-24:** +62 ± 16 with kira-18, in 860 games on OpenBench).
- **C9. Internal iterative reductions** (**done 2026-12-24:** +23 ± 10 with kira-18, in 2,210 games on OpenBench): a position with no remembered move is searched a ply less deeply.
- **C10. Whether the position is improving**, as an input to C2 and C4 (**done 2026-12-27:** +3 ± 2.5 in 31,962 games on OpenBench). Alone, each of the two gained about 5. As an input to C8 it passed late, with +2.7 ± 2.2 in 44,082 games, but against an older version, and all three together lost, so it is left out there until it has been matched again on today's `main`.
- **C11. Pruning by exchange evaluation in the main search** (**done 2026-12-24:** +29 ± 11 with kira-18, in 1,796 games on OpenBench).
- **C12. Continuation history**: how good a move has been after the move before it. *Tried 2026-12-27 on branch `test-c12`, for the order of quiet moves only: +0.7 ± 2.5 and undecided after 31,544 games, so not kept as written. Looked into the same day (journal): the weights hardly matter and it costs about 4% of the speed. Keeping half of the counts from one move to the next saves 2.5 ± 1.8% of the positions over whole games without the new table and sorting the moves only when the remembered one has not been enough makes the search 2.7 ± 0.5% faster. **Both together passed on 2026-12-27:** +19 ± 9 in 2,806 games on OpenBench. The new table itself is still left out: its own match ended in a failure, +0.4 ± 2.3 in 38,474 games. It can be tried again on top of them.*
- **C13. History pruning, singular extensions, and what follows them** in the published list. *History pruning failed on 2026-12-28 (-48 ± 14) and is left out; it can be tried again when quiet moves have a better record than the general one. Singular extensions with multi-cut passed on 2026-12-28: +7.4 ± 4.9 in 8,594 games; kept.*
- **C14. Time management that listens to the search** (**done 2026-12-29:** +18 ± 8 in 2,694 games on OpenBench): spend less when the best move has not changed for several depths, more when the score has just dropped, and scale by the share of positions spent on the best move. One at a time. Measure `GROWTH` in `limits.rs` again first: it was 5 before pruning and will be nearer 2. *All but the share of positions spent on the best move, which can still be tried.*
- **C15. Repetition and the fifty-move rule in the table**: no table cut-offs in the main line, none when the fifty-move count is nearly up; a draw score when a repetition is one move away and the mover is behind. Take up only if the game review still shows leads ending in repetition or fifty-move draws.
- **C16. Remove what no longer pays.** After C13, test again without the check extension and without killers, bounds [-5, 0]; what the search does as well without, goes. *Tried 2026-12-30 in local games: killers stay (-33 without them); without the check extension +30 and +26, match pending (branch `no-check-extension`).*

**Release 0.6.0 is done** (2026-12-25, decision 61), with kira-19, C3 to C5, C8, C9 and C11: about 3235 ± 23 on the CCRL Blitz scale (`results/game-review-calvin-0.6.0-2026-12-25/`). **The first tuning (C6) is done** (2026-12-26). The next game review needs opponents rated 3300 to 3500.

After every four or five kept items: a release (decision 37) and the game review, whose 700 games are also the match against the seven outside engines.

**With the next release, renew the GitHub page** (David, 2026-12-22):
- A graph of Calvin's Elo by release, in `README.md`, drawn by `cargo xtask chart`: one point for each release, only ratings measured against other engines (David, 2026-12-22). Each release adds a line to `docs/strength.txt`.
- Four badges: CI, the latest release, the licence, and the bot's blitz rating on Lichess (David, 2026-12-22). All but CI come from shields.io.

*Step C is done when* each item is kept or rejected by a match, the numbers are tuned, and a release carries the result.

### Step D. Data

The audit's finding: a round is about 7 million positions, and a network trains on four rounds. Authors who write about it recommend 100 million or more for small networks and about a billion for 256 hidden numbers. Step D may begin when step B is done; it need not wait for all of step C, but the games must be made by a search without the faults of step A.

- **D1. A trainer that uses the machine.** Raise the fixed number of parts a batch is split into from 6 to 32 or more, once; the same data then gives a different network than before, but still the same one on every machine. Read training data from disk in pieces, so that a billion positions need not fit in memory. Time it on a rented server and record it. **Built 2026-12-23:** 32 parts, positions read from disk in pieces, about twice as fast on six processors when built for AVX2; `PERFORMANCE.md`. On a rented server with 32 processors it goes through 10 million positions in about 5 seconds, no faster with 32 threads than with 8. **Done 2026-12-23.**
- **D2. Keep everything.** Training uses all positions made since the search was fixed, not the last four rounds. Publish the data or the seeds that regenerate it (principle 5). **Done 2026-12-23:** `levy learn` trains on every round from 21 on, and each result has the fingerprint of its data, which `kira-datagen` makes again from the seed.
- **D3. Scale up.** Generate until a training run has 100 million positions; at today's cost that is tens of dollars, to be approved by David before it is spent. Settle the number of positions a move for training games by a small test of 2,000, 5,000 and 10,000 at equal cost. **The small test, 2026-12-23: 2,000 stays,** ahead of 5,000 by 83 and 93 Elo and of 10,000 by 171 and 145 at equal cost (`results/positions-a-move-2026-12-23/`). It also corrects the price: 27 million positions took about 8 minutes on a C3-64, so 100 million take about 30, for under a dollar. And its best network beat kira-15 by 74 Elo at a fixed number of positions a move; the match on the clock was the next step. **Done 2026-12-23:** the match on the clock passed (+91 ± 33), and a network from 107 million positions then beat that one by 106 ± 33 on the clock and by 99 ± 7 at a fixed number of positions a move, for about a dollar (`results/hundred-million-positions-2026-12-23/`). They are kira-16 and kira-17, and kira-17 is built in. *For the next round:* seeds 21 to 24 are used, by the four sets of this run, so it must be number 25; `levy learn` would take 21. **Twice as many, 2026-12-24:** 216 million positions by kira-18 gave a network of the same width 80 ± 21 Elo more on the clock (`results/kira-19-2026-12-24/`).
- **D4. The two lineages** (decision 46), now on the fixed search: A continues from kira-15's games (kira-16 and kira-17 are its first two), B starts from random numbers. Measure both against the outside engines and each other; the stronger is the main line.
- **D5. Test the fade** (a hypothesis). The result of a game is taught as 0.998 to the power of the moves still to go, which the audit suspects of flattening Calvin's sense of a middlegame advantage. Train on the same data with 1.0, 0.999 and 0.998, and with a share of search score of 0.25, 0.5 and 0.75, and perhaps one that changes during training (`docs/background.md`, item 12). Compare by match, by the queen and rook against bare king checks, and by the scale table of the game review. Keep what is strongest; if 1.0 is as strong, keep it for being simpler.
  - **A test position** (David, 2026-12-23): Calvin 0.5.1 played 29.Nd4 where 29.Qh6+ or 29.Bxe4 wins, since it scores the attack about +0.9 at any depth and Stockfish about +3 (`results/missed-attack-2026-12-23/`). See what each network says there, beside the scale table. It is one position, so it illustrates and does not decide, and it is never trained on.
  - **Where to begin** (David, 2026-12-23): `results/judgement-by-position-2026-12-23/` found that the fade and the share of search score flatten the lessons about equally, and that kira-17 falls short even of what it is taught. So the first round is four networks from the same 107 million positions: today's lessons, and a quarter search score without the fade, each with 64 and with 128 hidden numbers (E1). If the new lessons win, a second round tells the two changes apart. A match on the clock decides, as a wider network is slower. **Run 2026-12-24: today's lessons stay.** The new ones lost by 42 ± 7 Elo with 64 hidden numbers and by 73 ± 7 with 128, at a fixed number of positions a move; `results/lessons-and-width-2026-12-23/`. So there is no second round to tell the two changes apart. Not tried: a larger share of search score (0.75), 0.999, and a share that changes during training.
  - **The scorecard:** measure every network kept, kira-18 first, on the 26,000 positions there. Watch the gap between positions with both queens on (141 for kira-17) and endgames (227), and not the size of the score alone, which any factor would change. It diagnoses and does not decide: the first network measured, 43 Elo stronger than kira-17, looks almost the same on it (143 and 232).
- **D6. Change the gate.** A new network is kept if it is not worse: SPRT with bounds [-5, 0], in place of having to win by [0, 10]. Rejected rounds' games stay in the data, as now.
- **D7. Score old positions again** with the newest network and search, and train on the new scores. Others report gains from this twice over; measure it once.
- **D8. Look at what Kira has learned** with the measures of `docs/operations.md`, item 22, for every network kept: passed pawns (old item 17), won endings (old item 11), the scale by phase. Training games started from endgames are tried only if the bare-king checks get worse.

*Step D is done when* a network trained on 100 million positions or more is built in, D5 to D7 each have a result, and the gate is the new one.

### Step E. A bigger Kira

Each item is a new network, trained on the data of step D and kept by a match at equal time, since a larger network is slower. Decision 34 (64 hidden numbers are enough) is reopened by decision 53 and is settled here.

- **E1. Width, again.** 128 and 256 hidden numbers on 100 million positions or more; 128 is tried together with the lessons of D5, as a network too small to learn them would hide what they are worth; 512 and 1,024 as the data passes a billion. **128 passed 2026-12-24:** +43 ± 16 on the clock against 64, from the same positions and lessons (`results/lessons-and-width-2026-12-23/`). It is kira-18. **256 passed 2026-12-24:** +15 ± 9 against 128, from the same 216 million new positions (`results/kira-19-2026-12-24/`). It is kira-19 and built in. 512 is next, on more data again. The published advice is to widen the one hidden layer to about a thousand before adding layers.
- **E2. A squared cut-off** in the hidden layer (the published name is SCReLU) in place of the plain one.
- **E3. Several outputs, chosen by how many pieces are left** (output buckets).
- **E4. Mirroring the board left to right** by the king's side, so each position teaches twice.
- **E5. Inputs that depend on where the king stands** (king buckets). Needs far more data; last.
- **E6. Inference that keeps up.** The views are worked out only for positions that are evaluated; the vector check in CI covers the new shapes; if safe code falls behind by a measured, SPRT-proven margin, the deviation procedure of `docs/standards.md`, section 6.1, applies.
- **E7. A training framework, if ours is the limit** (decision 48). When a training run on our own trainer takes longer than making its data, try `bullet` on the same data and compare the networks. Our trainer stays in the tree as the reference.
- **E8. Look into a more sophisticated network, with more features** (David, 2026-12-22). First research what richer inputs others describe, such as which pieces attack or defend each other, and what each costs in speed and data. Then try the promising ones after E1 to E5, each kept only by a match.

*Step E is done when* each item is kept or rejected by a match and the built-in network is the best of them.

### Step F. Scale and standing

- **F1. OpenBench** ([issue 6](https://github.com/kunwon1/calvin/issues/6)). May start any time after A2 and A3, and should be up before C6. The cloud tooling shrinks to what keeps a rented server from being forgotten; before that part is trusted, the two safeguards never yet seen to work are proved on the smallest server. Until OpenBench runs, timed matches run through Levy on a rented server with the tooling as it is, and no new feature is added to it.
- **F2. Several threads** (lazy SMP: every thread searches from the root and they share the table, which is already built for it). Measured at about 70 Elo for each doubling by one author. With it, the thread sanitiser in CI.
- **F3. Unbalanced test openings** (a published set such as UHO) once more than about half of test games are drawn; logged in `PROVENANCE.md` like the present set.
- **F4. Mutation testing** in the scheduled workflow, and signed release files, both promised in `docs/standards.md` and not yet there.
- **F5. Rating lists.** Read each list's rules on originality and disclosure, state how Calvin meets them, and submit.
- **F6. Syzygy tablebases:** decided, never in games (decision 62). Any tablebases Calvin plays with are its own (section 5).

### Step G. Frontier

Close the gap to the top engines; the research bets are in `docs/background.md`, Appendix A.

## 5. Long-term and parked

**Long-term goals** (David, 2026-12-23), wanted but not scheduled:

- **As many clients and interfaces as possible, in addition to UCI.** Candidates to look into: the XBoard protocol (CECP), and USI and UCCI, which programs for shogi and xiangqi use.
- **As many chess variants as possible, the eastern ones included,** such as xiangqi, shogi, janggi and makruk (old item 19). Each needs its own rules code and almost certainly its own network, trained from its own games; the eastern ones also need other boards, pieces and, in shogi, drops, which today's 64-square board cannot hold. Chess960 is the first, added on 2026-12-23 as a fun distraction from the plan (David); its starts could also be tried as a source of varied training games in step D.
- **Calvin packaged with Linux distributions**, such as Debian, Fedora and Arch. Each has its own rules and its own people who decide. Look into early: what they ask of the network, which is data made by training and not source code, and a build without the internet, which the engine's lack of third-party crates should make easy.
- **Calvin in the browser** (David, 2026-12-24): the engine compiled to WebAssembly or an equivalent, and a small chess app as a proof of concept, on a web page where anyone can play against Calvin. The engine runs on the visitor's own computer, so no server does the thinking. Look into early: the search's threads and clock, which a browser provides differently; the size of the network in the download; and the speed against the normal build. The rule against third-party crates in the engine stays, so what connects it to the page belongs in a crate of its own. *Started 2026-12-26* (decision 63): one can play against Calvin or watch it play itself at https://kunwon1.github.io/calvin/, which every push to `main` brings up to date (`.github/workflows/page.yml`).
- **Our own endgame tablebases, Milton** (David, 2026-12-26; *tentative*): exact results for every position with few pieces, like Syzygy's, worked out by our own code from the rules of chess alone. Decision 51 stands until David takes this up.
  1. **Start with three pieces and go up from there.** King and pawn against king comes first, then the rest of the three-piece endings, then four pieces.
  2. **Build them incrementally,** each ending from the smaller ones already finished, without rebuilding those. A pawn can promote, so exact results for king and pawn need king and queen, and king and rook, against king: those two small tables belong to the first step. A bishop or a knight alone cannot win, so those endings are simply draws.
  3. **Store them efficiently,** probably in a binary format of our own. To choose: whether to keep only win, draw or loss, or also the distance to the win, and how to use symmetry to leave positions out.
  4. **Test them against Syzygy for accuracy,** every position where the tables are small enough. Syzygy is only compared with: nothing of it goes into our tables, the engine or the training data. It is an outside testing tool, as Stockfish is (decision 62).
  5. **Then try them in training Kira.** Three networks, alike in everything but their data:

     | Network | Training data |
     |---|---|
     | Kira-A | Self-play only |
     | Kira-B | Self-play and positions from our tablebases |
     | Kira-C | Self-play, with games decided by our tablebases once they reach one |

     Measure which plays best, both with and without the tablebases during games. The hope is that Kira learns the opposition, zugzwang, fortresses, bishops of the wrong colour, the drawing exceptions of rook pawns, king races, and the difference between being ahead in material and being able to win, all derived from the rules of chess. Three pieces can teach only some of these: the bishop of the wrong colour, for one, needs four.

**Parked.** Not scheduled. Each keeps its notes in `docs/background.md`.

| What | Why parked |
|---|---|
| Our own CUDA trainer (`kira-cuda`) | Dropped, decision 48 |
| Milton, our own endgame tablebases | A very large detour for a few Elo, decision 51; a tentative plan is among the goals above |
| A home-built coordinator and worker for other people's computers (old item 18) | OpenBench does it, decision 55 |
| A research round on extra features, and a self-made opening book (old item 20) | After step C |
| A self-hosted CI runner | Was for GPU tests |

## 6. Open questions for David

1. **Where OpenBench runs** (issue 6): answered, on a small rented server that is always on (decision 57). Its price is still to be approved.
2. **The budget for step D:** generating 100 million positions and more is tens of dollars, not cents.
3. **Overflow checks in released builds:** answered, they stay (decision 56).
4. **Syzygy** (F6): answered, never in games, only to test our own tablebases (decision 62).
5. **How far trust's precedence reaches** (`docs/standards.md`, section 9): the working reading is tools and test data around the engine only.
6. **The yardstick for the Stockfish goal** is proposed, not agreed (`docs/background.md`). It does not matter for a long time.
7. **Branch protection on `main`:** answered. David turned it on on 2026-12-21: every CI job must pass first, for administrators too, with no force pushes. `CONTRIBUTING.md` says how to push.

## 7. Where the old plan went

The old `PLAN.md` is in git history at commit `15c9f96`. Results and reports written before 2026-12-21 refer to its sections and items by number; the numbers are kept in the new files.

| Old | Now |
|---|---|
| 1 Summary, 2.1–2.3 Goal, milestones, build steps | This file, sections 1, 2 and 4; 2.1 in full in `docs/background.md` |
| 2.4 Progress | `docs/journal.md` |
| 3 Architecture | `ARCHITECTURE.md` for the code as it is; this file, section 4, for where it is going |
| 4 Zero knowledge, 5 Sourcing, 6 Rust, 7 Testing, 8 Measuring strength, 9 Trust, 10 Interface, 11 Repository | `docs/standards.md`, same numbers |
| 12 Compute | `docs/operations.md`, same numbers |
| 13 Decision log | `docs/decisions.md` |
| 14 Open items 3 to 10 | This file, sections 4 (A8) and 6; their old wording is in `docs/background.md` |
| 14 Open items 13, 14, 16, 21, 22 | `docs/operations.md` |
| 14 Open items 11, 12, 17 to 20 | `docs/background.md` |
| 14 Open item 15 | Done; `docs/journal.md` |
| Appendix A, Sources | `docs/background.md` |
