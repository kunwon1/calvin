# Calvin — project plan

*Consolidated 2026-12-19 from the planning conversation of the same day. Status, 2026-12-21: build steps 1 to 4 are done and step 5 has begun; Calvin 0.3.0 is released; see section 2.4. The repository is public on GitHub.*

## 1. Summary

Calvin is a chess engine written from scratch in Rust: an alpha-beta search with a small neural network (NNUE) for evaluation. It is given the rules of chess and nothing else. Everything it knows about what makes a position good, it learns by playing itself.

The stretch goal is to score 60% or better against Stockfish at full strength. That is very probably out of reach (section 2), and the project is worth doing anyway.

| Name | What it is | Status |
|---|---|---|
| **Calvin** | The engine: rules, move generation, search, clock, UCI | Released, 0.3.0 (2026-12-21) |
| **Kira** | The learned evaluation: network, inference code, self-play data generator, trainer | In use; kira-15 is built in |
| **Levy** | The testing harness: schedules and records matches run by a trusted external runner | In use: runs learning rounds and network matches |
| **Milton** | Self-generated endgame tablebases | Named, not scheduled |
| **Scruffles** | Reserved for the next thing that needs a name | Unassigned |

Five standing principles govern every later choice. Each has its own section.

1. **Zero knowledge.** No hand-written evaluation, ever. Rules built in; everything else learned (section 4).
2. **Clean-room discipline, held as an internal standard.** No external chess code or data. Not claimed publicly (section 5).
3. **Exemplar Rust.** Strictly safe and standards-compliant; deviations only where there is no alternative, each one registered (section 6).
4. **Testing is first-class.** Tests with every change, enforced by CI and git hooks (section 7).
5. **Community trust is a top priority.** Trusted tools, standard settings, everything published, AI assistance disclosed up front (section 9).

Where correctness and speed conflict, correctness wins and the cost is measured and written down.

## 2. Goal and milestones

### 2.1 What 60% against Stockfish means

- **60% is about +70 Elo over Stockfish.**
- **The best challenger in the world is about 60 Elo behind.** In the TCEC Season 29 superfinal (2026), Stockfish beat Reckless +41 =36 −23 over 100 games, so the number two engine scored 41%.
- **The target moves.** Stockfish 18 (early 2026) and Stockfish 19 (September 2026) each claimed up to about 45 Elo over their predecessor. Stockfish is tested on a volunteer network with thousands of cores.
- **"Max settings" needs a definition.** From balanced openings at long time controls, top engines draw nearly every game. Proposed yardstick: same machine, same threads and memory, unbalanced openings each played twice with colours swapped, at both a short and a long time control.

The conventional approach will not reach 60%, because it is what Stockfish already does with far more compute. The rungs on the way are real achievements. The Elo figures are estimates from how comparable engines have progressed, not measurements.

| Rung | Roughly | Outlook |
|---|---|---|
| Beats every human | ~2900+ | Reachable on one desktop |
| Solid NNUE engine | ~3300–3400 on the CCRL list | Reachable with patience |
| Top 30 | ~3500+ | Compute-bound |
| Top 10 | Within ~50 Elo of Stockfish | Multi-year, needs far more cores |
| Runner-up class | ~40% against Stockfish | Took Reckless about two years from its first NNUE to a TCEC superfinal |
| 60% against Stockfish | +70 | Needs something Stockfish is not doing |

### 2.2 Major milestones

**Major milestone 1: it plays a whole game in real chess software.** Calvin loads as a UCI engine and completes a game from first move to checkmate, stalemate or draw, with no illegal moves, crashes or time forfeits. Skill does not matter.

- Done means: a full game finished in each of **Cute Chess** and **Arena** (playwitharena.de) on Windows 10, and a few hundred automated games against itself under fastchess with zero illegal moves or crashes.
- Reached at the end of build step 1.

**Major milestone 2: it beats David (rated 1385).**

- Done means: Calvin wins a single game against David, at a time control of David's choosing.
- Expected during build step 4, once Kira has been through enough self-play rounds to understand material and basic piece activity. There is no hand-written evaluation to fall back on, so this depends on the self-play generator and the trainer both working. How many rounds it takes is unknown until we run it.
- If it stalls: more rounds and more games per round first; then a deeper search during data generation and a larger first network. Hand-written evaluation terms are not an option.
- Which rating pool the 1385 comes from shifts the target by a couple of hundred points at most and does not change the plan.

### 2.3 Build steps

1. **Skeleton.** Repository, licence, CI, hooks, board, move generation, move-count (perft) suite passing, UCI loop, a chooser that picks any legal move. **→ Major milestone 1.**
2. **Search core.** Basic alpha-beta, transposition table, a capture-settling search at the leaves, time management, `bench`. The evaluator is a plug-in interface, filled for now by a Kira network with random weights. Strength cannot be measured yet, so correctness is checked with forced-checkmate positions from our own generator, which a correct search must solve whatever the evaluation says.
3. **Kira pipeline.** Network inference inside Calvin with incremental updates, a compact position format, the self-play data generator, and the CPU reference trainer with numerically checked gradients. Ends when one full loop runs: generate games, train, load the new network.
4. **Bootstrap.** Repeat the loop from a random network. Each new network must beat the previous one in an SPRT match to be kept. Port the trainer to CUDA when the CPU version becomes the bottleneck. **→ Major milestone 2** when a round's network beats David.
5. **Real search.** The standard pruning, reduction and history techniques, each addition SPRT-gated. This waits until now because those techniques can only be tuned against an evaluation that means something.
6. **Scale.** Multi-threaded search, bigger Kira architectures, automated parameter tuning, OpenBench, first public release and rating-list submission.
7. **Frontier.** Close the gap to the top engines; consider the research bets in Appendix A.

### 2.4 Progress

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

## 3. Architecture

### 3.1 Calvin: the engine

- **Board and rules:** bitboards; slider attacks from lookup tables whose magic numbers are found by our own search.
- **Search:** alpha-beta, built up from published descriptions of each technique, with every numeric parameter tuned by our own runs. The eventual toolkit: iterative deepening, principal variation search, aspiration windows, transposition table, capture-settling (quiescence) search, null-move pruning, late move reductions, futility and reverse futility pruning, late move pruning, singular extensions, history heuristics, and multi-threaded search.
- **Interface:** UCI (section 10).

### 3.2 Kira: the evaluation

- **The network:** a file of numbers, versioned Kira-1, Kira-2 and so on, built into the Calvin binary.
- **Expected evolution:** a simple two-perspective network with one hidden layer first; later, inputs that depend on king position, multiple output heads by game phase, mirroring, extra layers, and threat-style inputs.
- **Inference:** runs inside Calvin with incremental updates, since a move changes only a few inputs.
- **Data generator:** Calvin playing itself and recording positions with their outcomes.
- **Trainer:** written by us (3.3).

### 3.3 Kira's trainer

**Our own trainer, with no machine-learning framework: a CPU reference first, then CUDA.**

Scope: a data loader that turns self-play positions into batches of active input features; a forward pass (sparse first layer, activation, one or two small dense layers, loss against game result and search score); hand-derived gradients for those operations; an Adam optimiser with a learning-rate schedule; export of the weights to the integers Calvin's inference uses. Estimated 2,000–3,000 lines.

1. **CPU reference trainer.** Slow and plain, 100% safe Rust. Gradients checked numerically. Can already train small networks.
2. **CUDA port.** Each operation becomes a GPU kernel and must match the CPU reference on the same batch before it is trusted.
3. **Speed.** Target several hundred thousand positions per second. Mostly data-loader work.

Known risks: wrong gradients fail silently as a weaker network (hence step 1); the sparse layer's backward pass has many positions updating the same weights at once; the exported integer network must evaluate identically in the trainer and in Calvin.

Deferred: a much larger network would need a small automatic-differentiation library of our own. Decide once the simple trainer works.

## 4. Zero-knowledge evaluation

**There is no hand-written evaluation, at any stage.**

- **Rules are built in.** Calvin's move generator is the interface that only permits legal moves. The rules are not learned, because search needs an exact implementation of them to look ahead at all.
- **Everything else is learned from our own simulations.** No public datasets, no pre-trained networks, no borrowed evaluation or probability tables. Kira starts as random numbers. Calvin plays itself, the rules decide who won, Kira is trained to predict the result, and the loop repeats.
- **Piece values inside the search are learned too.** Some standard search techniques order or prune captures using fixed piece values. Hard-coding those would be human chess knowledge entering through the search. Calvin gets them from our own training, either read out of Kira or fitted from self-play games (a design detail for build step 5). Until such values exist, the search uses only techniques that do not need them.
- **Expect a slow start.** Random play seldom reaches checkmate, so early games are mostly draws and carry little signal.
- **Scope.** "Zero" covers what Kira knows. The search techniques are human-designed algorithms.

## 5. Sourcing rules and licensing

### 5.1 Clean room as an internal standard

**Clean room is the standard we hold ourselves to, not a claim we make.** Publicly we do not use the words. The README describes what was actually done and points to the provenance log.

The reason: the code is written by an AI model trained on public text, which includes open-source chess engines. It writes from algorithm descriptions and does not reproduce any engine's source, but it cannot certify it has never seen them, as a formal clean-room team would.

Rules:

1. **No external chess code.** Nothing copied, ported or translated from any engine, trainer or chess library. No chess crates as dependencies.
2. **No external chess data.** No training sets, pre-trained networks, opening books, endgame tablebases, tuned parameter values, piece-square tables, magic numbers or hash keys from elsewhere. Every constant in the repository is derived or tuned by our own code, and that code is kept in the repository.
3. **Sources we work from:** the rules of chess, published papers, and prose descriptions of techniques. We do not read other engines' source to implement a feature.
4. **Provenance log.** Each technique gets a line in `PROVENANCE.md` naming the paper or description it was implemented from.

Consequences: no third-party trainer; no Syzygy tablebases (Milton would generate our own).

**Test openings: trust overrides the sourcing rule (decided 2026-12-19).** Levy uses standard published opening sets to start test games, because that is the choice that is best for community trust: our results are then comparable with everyone else's. This overrides the earlier decision that test openings come from our own generator. They never enter the engine and never touch training: self-play games that produce Kira's training data start from positions made by our own generator, with no external opening set involved.

### 5.2 What sits outside the line

| Thing | Status | Why |
|---|---|---|
| Rust compiler and standard library | Allowed | General tooling |
| NVIDIA CUDA toolkit and runtime | Allowed | General tooling needed to build and run our own kernels |
| fastchess as match runner | Allowed | Test tool, never linked or shipped |
| Other engines as opponents | Allowed | Measuring, not borrowing. Their games are never training data |
| Published move-count (perft) reference numbers | Allowed | Mathematical facts used only to check move generation |
| Standard published test opening sets | Used, harness only | Best for trust; never in the engine, never in training data |
| UCI protocol | Allowed | A public interface specification |
| Machine-learning frameworks | Not used | We write our own trainer |

### 5.3 Licence

- **GPL-3.0-or-later.** Copyright holder: **David Moore**.
- **Additional permission for NVIDIA's libraries.** The GPU trainer links against NVIDIA's proprietary CUDA libraries, and the GPL restricts distributing such a combination. As sole copyright holder David can grant an additional permission under GPL version 3 section 7. Scope: the `kira-cuda` crate only. The text is to be drafted when the licence files are written, in our own wording or the standard GPL form. This is not legal advice; if the project takes outside contributions or commercial interest, have a lawyer read it.

## 6. Rust standards

**Calvin is to be an exemplar of correct, standards-compliant Rust.** No safety feature of the language is switched off if there is any way to avoid it.

### 6.1 Deviation policy

**A deviation from these standards is allowed only when there is no other alternative.**

- **The compliant version is always written first.**
- **Every deviation is recorded in two places**, with no exceptions:
  1. **`DEVIATIONS.md`** at the repository root, the single register. Each entry has an identifier (`DEV-001`, …), the rule broken, the file and item, the alternatives tried and why each failed, the measurements where speed is the reason, and who approved it and when.
  2. **A comment at the code site** carrying the same identifier and a one-line reason. For `unsafe` this sits beside the `// SAFETY:` comment: one explains why the code is sound, the other why it was allowed to exist.
- **CI checks both directions.** Every `unsafe` block, lint exception and coverage exclusion must carry an identifier that exists in the register, and every register entry must point at code that still exists. Removed deviations are marked retired, not deleted.
- **The register exists from the first commit and starts empty.**
- **Pre-approved places.** David has approved `unsafe` in advance in four places: array lookups in move generation and evaluation; the transposition table shared across threads; vector instructions in Kira's inference; and the GPU binding. No further sign-off is needed there. Pre-approval does not waive the no-alternative test or the registration.
- **In the first three of those, a measured speed loss counts as "no alternative".** The procedure:
  1. Build the safe version and make it as fast as safe code allows.
  2. Build the `unsafe` version behind the same interface.
  3. The `unsafe` version must **pass an SPRT match** against the safe version: it must win more games, not merely run faster. A benchmark alone does not justify a deviation. Both the match result and the benchmark numbers go in the register entry.
  4. Only then does the `unsafe` version become the default. The safe version stays in the tree as a build option and as the reference the `unsafe` one is tested against.
- **Anywhere else**, speed does not qualify, and a deviation needs David's explicit approval as well as the written case.

### 6.2 What is banned

Enforced by the compiler or linter, not by convention:

| Banned | Enforced by | What we do instead |
|---|---|---|
| `unsafe` in any form | `unsafe_code = "forbid"` in every crate except `kira-cuda` | Safe code |
| Unchecked indexing and arithmetic | Follows from the `unsafe` ban | Types with compiler-known ranges, fixed-size arrays, iterators |
| `transmute`, raw-pointer casts | Follows from the `unsafe` ban | `From` / `TryFrom`, byte-conversion methods |
| `static mut`, unsynchronised shared state | Follows from the `unsafe` ban | `const` tables, `LazyLock`, atomics |
| Lossy `as` casts | Clippy cast lints | `From`, `TryFrom`, explicit `wrapping_*` / `checked_*` / `saturating_*` |
| `unwrap`, `expect`, `panic!`, panicking indexing on outside input | Clippy restriction lints in input-handling crates | `Result` with real error types, exhaustive `match` |
| Blanket `#[allow(...)]` | Clippy `allow_attributes` lints | `#[expect(lint, reason = "...")]`, registered as a deviation |
| Nightly-only features | Pinned stable toolchain | Stable Rust only |
| Silent integer overflow | Overflow checks on in all profiles, including shipped builds, until a measurement justifies otherwise | Arithmetic with the intended behaviour stated |

### 6.3 Safe designs for the three hot spots

- **Array lookups.** `Square`, `Piece`, `Colour` and similar are small enums, and tables are fixed-size arrays indexed by those types, so the compiler can prove most accesses in range and remove the check itself. Where it cannot, the check stays.
- **Shared transposition table.** The classic design relies on deliberate data races, which Rust treats as undefined behaviour. We store entries in atomics and validate each read against its key. Fully safe and essentially free.
- **Vector instructions.** Rust's portable vector library is still nightly-only, so it is out. Kira's inference is written as plain loops over fixed-size arrays, shaped so the compiler vectorises them itself, and we ship a separate binary per CPU level. CI inspects the generated code for the hot loops so a compiler upgrade cannot silently lose the vectorisation. Explicit vendor intrinsics are the `unsafe` alternative that would go through 6.1; which of them recent Rust allows without `unsafe` must be checked against the official documentation at that point.

Expected price: single-digit to low-double-digit percent in speed, worth a handful of Elo. That is a guess. Each comparison is logged in `PERFORMANCE.md`, so the cost of safety is documented.

### 6.4 The GPU binding: `kira-cuda`

Calling NVIDIA's CUDA driver is a foreign-function call, and Rust requires `unsafe` for every one. There is no safe way to write our own CUDA trainer, so this passes the no-alternative test outright.

Contents:

- **GPU kernels** in CUDA C (forward pass, backward pass, weight update), compiled by NVIDIA's compiler at build time.
- **Bindings** to the handful of driver functions we need, written by us from NVIDIA's public documentation.
- **A safe wrapper**, the only part the rest of the workspace sees: sizes checked before every call, card memory released automatically by its owning value, every driver status code returned as a `Result`.

Containment:

- It is the only crate where `unsafe` is permitted. Every block has a `// SAFETY:` comment (linter-enforced) and a deviation entry.
- It is used only for training. **The Calvin engine binary that ships contains no `unsafe` from this crate**, and CI proves it by checking the engine's dependency tree.
- It is optional. The workspace builds and passes its tests with no CUDA toolkit installed.

**Caveat: the kernels are outside Rust's guarantees entirely.** They are C-family code, so the Rust-side `unsafe` is the smaller part of the risk.

- A kernel bug shows up as wrong numbers or a crashed training run, not a compile error.
- Rust's undefined-behaviour checker (Miri) cannot follow foreign calls.
- The GPU-versus-CPU agreement tests are therefore the primary safeguard. No kernel is used for real training until it matches the CPU reference on the same batch.
- Kernel code is compiled with all warnings as errors, kept small, and each kernel is paired with its agreement test.
- Blast radius is limited to training. A bad network would be rejected by the SPRT gate. Calvin during a game cannot be affected.

### 6.5 Toolchain and hygiene

- **Edition 2024.** Toolchain pinned in `rust-toolchain.toml`; minimum supported version declared and tested in CI.
- **Formatting:** `rustfmt` defaults, checked in CI.
- **Linting:** one shared `[workspace.lints]` table. Clippy `all` and `pedantic` at deny level, plus the restriction lints in 6.2. Warnings fail CI.
- **Dependencies:** the engine has **zero third-party crates**, only the standard library. Development tools may be external. `Cargo.lock` is committed; `cargo-deny` checks licences and advisories for anything added.
- **Licensing hygiene:** `LICENSE` file, SPDX identifier in every source file, REUSE-compliant layout.
- **Versioning:** Semantic Versioning, a Keep-a-Changelog changelog, signed release tags.
- **Repository documents:** `README`, `CONTRIBUTING`, `ARCHITECTURE.md`, `PROVENANCE.md`, `DEVIATIONS.md`, `PERFORMANCE.md`.
- **Platforms:** developed on Windows; Linux and macOS built and tested in CI.

### 6.6 Design rules

Following the Rust API Guidelines:

- **Make illegal states unrepresentable.** Newtypes for `Square`, `File`, `Rank`, `Piece`, `Colour`, `Bitboard`, `Move`, `Score`, `Depth`.
- **Standard traits** wherever they make sense; `Display` and `FromStr` for anything with a text form.
- **Errors are types.** Each crate has an error enum implementing `std::error::Error`. Nothing typed by a GUI or a user can crash the engine.
- **`#[must_use]`** on results and pure functions. **`const fn`** for table construction, so lookup tables are computed at compile time by our own code.
- **Standard naming**, private fields, small public surface.
- **Concurrency:** scoped threads, channels and atomics from the standard library. No global mutable state.
- **Determinism:** our own seeded random number generator; a single-threaded search is bit-for-bit reproducible.

### 6.7 Workspace layout

| Crate | Contents | `unsafe` |
|---|---|---|
| `calvin-core` | Board, pieces, moves, move generation, position text format | Forbidden |
| `calvin-search` | Alpha-beta, transposition table, time management | Forbidden |
| `calvin` (binary) | UCI front-end, `bench` | Forbidden |
| `kira-net` | Network definition and inference | Forbidden |
| `kira-datagen` | Self-play game generator | Forbidden |
| `kira-train` | CPU reference trainer, optimiser, export | Forbidden |
| `kira-cuda` | GPU kernels and bindings | Permitted, registered, quarantined |
| `levy` | Testing harness | Forbidden |
| `milton` (later, if built) | Endgame tablebase generator and prober | Forbidden |
| `xtask` | Project automation in Rust, no shell scripts | Forbidden |

## 7. Testing

**Everything has tests where a test is possible, CI enforces it, and git hooks catch problems before CI does.**

### 7.1 Rules

- **No code without tests.** A change that adds or alters behaviour includes its tests in the same commit.
- **Coverage floor, enforced in CI.** Starting numbers: 95% for `calvin-core` (the rules of chess, where a bug is silent and fatal) and 90% for the workspace overall, to be adjusted once real code exists.
- **Coverage ratchet.** Coverage may not go down from one commit to the next.
- **Mutation testing.** A scheduled job plants small bugs and reports any that no test catches. Survivors are treated as missing tests.
- **Every bug gets a regression test first**, written before the fix.
- **Where a test is not possible, say so in the code**, as a registered deviation. Known cases: GPU kernels on machines without a GPU, and timing-dependent clock handling.
- **Tests are deterministic.** Fixed seeds, no dependence on wall-clock time or machine speed.

### 7.2 Kinds of test

- **Unit, integration and doc tests.** Every documentation example is compiled and run.
- **Move-count (perft) suite** as the correctness oracle for the rules.
- **Property-based tests** with our own generator: make-then-unmake returns the identical position; text forms round-trip; incremental network state equals a from-scratch recomputation; hash keys match a from-scratch hash.
- **Forced-checkmate positions** from our own generator, for the search.
- **Fuzzing** of the two parsers that receive outside input (UCI commands and position strings).
- **Debug assertions** on internal invariants, active in all test builds.
- **Miri** on the safe crates; **thread sanitiser** on the multi-threaded search.
- **GPU-versus-CPU agreement tests** for every kernel, run on this machine.
- **Documentation:** every public item documented; the documentation build has no warnings.

### 7.3 One definition of "passes"

Every check is a subcommand of the project's own `xtask` tool. The hooks and CI call the same subcommands, so "passes locally" and "passes in CI" cannot drift apart.

### 7.4 Git hooks

Hooks live in a committed `.githooks/` directory, switched on by `cargo xtask install-hooks`. No external hook framework.

| Hook | Runs | Budget |
|---|---|---|
| `pre-commit` | Format check, Clippy at deny level, unit and doc tests for the crates touched, licence-header check, deviation-register check, no stray debug output | Under a minute |
| `commit-msg` | Commit message format; `bench` fingerprint present when engine behaviour changes | Instant |
| `pre-push` | Everything CI's main job runs: full tests, perft suite, documentation build, dependency checks, coverage floor and ratchet | A few minutes |

Hooks can be bypassed locally, so CI stays the authority. Branch protection on the main branch requires every CI job to pass.

### 7.5 CI checks

Required on every push:

- format check; Clippy at deny level; documentation build;
- tests on Linux, Windows and macOS; minimum-supported-version build;
- builds for each CPU level (baseline, AVX2, AVX-512, ARM64);
- coverage floor and ratchet;
- `cargo-deny`; licence-header check; deviation-register check;
- Miri job; fuzz smoke run; thread-sanitiser job;
- `bench` fingerprint matches the number declared in the commit message;
- a short sanity match against the previous build (catches crashes, illegal moves, time losses);
- the engine's dependency tree contains no crate that permits `unsafe`;
- the vectorisation check from 6.3.

Scheduled, because they are slow: mutation testing, long fuzzing runs, GPU agreement tests on the self-hosted runner.

Release workflow: tagged, signed binaries with the network built in.

## 8. Measuring strength

- **SPRT** (sequential probability ratio test) is the gate. New plays old until a statistical test accepts or rejects the change, using as few games as possible. No change merges on intuition.
- **What is gated:** every search change, every new Kira network, every speed-based deviation.
- **Runner: fastchess.** It is the match manager Stockfish's testing network uses. An exact released version is pinned and recorded with every result. Levy drives it and never referees games itself.
- **Standard settings:** community-standard time controls (a short one of roughly 8 seconds plus 0.08 per move, a long one of roughly 40 plus 0.4), each opening played twice with colours swapped, conventional adjudication thresholds. Fixed node counts per move for early work, when changes are large and resolve in few games.
- **Test openings:** a standard published opening set, pinned to an exact version and named with every result: `8moves_v3` (decision 32), kept in `openings/` with its source and checksum in PROVENANCE.md.
- **Levy's job:** queue and schedule matches so testing and data generation never overlap on the six cores; record every result with its full context. It is written as a worker that takes a job and returns a result file, so it can run on other machines later.
- **Levy stays thin.** OpenBench is the community-standard framework for running and publishing SPRT tests. The path is Levy on this machine now, and a standard OpenBench instance once results are published or more machines join. This needs a `bench` command and a build entry point OpenBench can call.
- **Parameter tuning:** automated tuning of search constants once the search is feature-complete.
- **Absolute rating:** periodic matches against engines of known rating (decision 42). First done 2026-12-21: four versions of Lynx and three of Blunder, 100 games each at the CCRL Blitz time control, put 0.3.0 at about 2500 ± 35 on that list's scale (`results/outside-yardstick-2026-12-21.txt`). Since 2026-12-21 a Lichess bot plays every release (section 14, item 14). Later, rating-list submission.
- **Game review:** Stockfish judges the moves of Calvin's games, and nothing else (decision 45); the first review is in `results/game-review-2026-12-21/`, and the measures to keep for every network are in section 14, item 22.
- Hosted CI runners are too noisy for Elo measurement. Real SPRT runs happen on David's computer or on rented servers (section 12.3), never mixing machine types within one timed match.

## 9. Community trust

**Where a choice is between doing something our own way and doing it the way the computer-chess community already trusts, the trusted way wins.**

**Precedence (decided 2026-12-19): when trust conflicts with the sourcing rules, trust wins.** The first case was test openings (5.1). The working reading of how far this goes, to be corrected by David if wrong: it applies to things used around the engine, such as test tools and test data, which never enter the engine or its training. It does not reach into zero knowledge: nothing external is used to produce what Kira learns.

- **AI assistance is stated plainly at the top of the README.** First thing a reader sees. The same statement goes in release notes and any rating-list or tournament submission. Commits written by the assistant carry a co-author line.
- **No "clean room" claim.** Public wording describes what was done and points to `PROVENANCE.md`.
- **Reproducible claims.** Every strength figure comes with the runner version, exact command, opening set, time control, hardware, both engine versions and the full game records.
- **The `bench` fingerprint** in every commit that changes behaviour.
- **Everything published:** source, every Kira network, the training data or the seed to regenerate it, and the test logs.
- **Provenance, deviations and performance logs are public.**
- **Play by the lists' rules.** Read each rating list's or tournament's originality and disclosure rules before submitting, and state how Calvin meets them.
- **Modest claims.** Report what was measured, with error bars, and say what was not tested.

### 9.1 README opening (approved by David 2026-12-19)

> **Calvin is written with an AI assistant.** The code in this repository is written by Claude, an AI model made by Anthropic, under the direction of David Moore, who sets the goals and makes the design decisions.
>
> Calvin is given the rules of chess and nothing else. Its evaluation is learned entirely from games it plays against itself, starting from random numbers. No code or data from other chess engines is copied into it, and `PROVENANCE.md` records the paper or description each technique was implemented from.
>
> We do not call this a clean-room implementation. The AI model was trained on public text, which includes open-source chess engines, so that claim could not be verified.

## 10. Interface

**UCI is the only protocol needed.** Every chess application and test tool speaks it.

- Commands: `uci`, `isready`, `ucinewgame`, `position`, `go` (clock, depth, nodes, move time, infinite), `stop`, `quit`.
- Options: `Hash`, `Threads`, `MultiPV`, `Move Overhead`; later `UCI_Chess960` and `Ponder`.
- Also: a `bench` command that searches fixed positions and prints a node count, used as the behavioural fingerprint of each commit.

## 11. Repository and CI infrastructure

- **Repository:** public from the first commit, on David's personal github.com account, named `calvin`.
- **Hosted runners** for everything that does not need the GPU.
- **This machine as a self-hosted runner, restricted to David's own commits.** A public repository with a self-hosted runner is a known risk, since a careless workflow would run a stranger's pull request on this desktop. Required safeguards:
  - Runner jobs trigger only on pushes to the main branch, on a schedule, or manually. Never on pull-request events.
  - The repository's approval-before-running setting for outside contributors is at its strictest level.
  - The runner runs under a dedicated, unprivileged Windows account with no access to David's files, and only while GPU tests are wanted.
  - Fallback: drop the runner, run the GPU tests locally from the pre-push hook, and publish the logs.

## 12. Compute

### 12.1 The machine

- **CPU:** Intel i5-9500, 6 cores, 6 threads. AVX2, no AVX-512.
- **GPU:** NVIDIA GTX 1060, 6 GB.
- **OS:** Windows 10.

What follows. All figures are rough estimates to be replaced by measurements.

- **Milestones 1 and 2 are comfortably within reach.**
- **Testing is the tightest constraint.** About five games run at once. An SPRT of several thousand games takes most of a day, so expect one or two tested changes per day.
- **Data generation is CPU-bound and shares the same cores.** Tens of millions of positions a day: plenty for the first small networks, far short of the billions top networks train on.
- **The GPU is fine for training NNUE-sized networks**, in hours per run. It is too small for large transformer networks.
- **Testing, data generation and David's own use compete.** Long jobs run overnight; Levy's scheduler keeps them from overlapping.
- **AVX-512 builds cannot be verified on this machine.**

**Ceiling.** One six-core desktop will take Calvin well past any human player and, with patience, to a respectable rating-list entry. The upper rungs are bound by cores, not ideas.

### 12.2 CUDA version

**Pin CUDA Toolkit 12.9 with NVIDIA's 580 driver branch.** The GTX 1060 is a Pascal-generation card; CUDA 13.0 removed the ability to compile for it, and NVIDIA's guidance for these cards is toolkit 12.9 with driver branch 580, the last branch that supports them.

- The pin goes in the build configuration and the README. The build refuses a toolkit it was not written for.
- Our kernels use only basic CUDA features, so nothing we need is missing.
- On a newer card the kernels should compile unchanged; the agreement tests would confirm it.
- To confirm when the trainer is designed: the exact 12.9 patch release and the minimum driver version it needs.

### 12.3 Cloud compute

First planned as an optional later lever; in regular use since 2026-12-21 for learning rounds, timed SPRTs, outside-engine matches and the game review.

- **Helps most:** self-play data generation and SPRT testing, both CPU-bound and cleanly divisible.
- **Helps less:** training NNUE-sized networks, which the local GPU handles.
- **Free to prepare for now:** the data generator and Levy are workers that take a job and return a result file, deterministic from a seed, so remote results can be spot-checked locally.
- **Constraint:** a single timed SPRT should not mix machine types. Fixed-node tests have no such limit.
- **Cost control:** short-lived interruptible instances suit this work. Set a budget before the first rental.

**Decided 2026-12-20** (decision 26): OVH Public Cloud, project calvin-dev, driven through OVH's official `ovhcloud` program; C3-64 servers (32 virtual cores, 64 GB) by default, at $0.8616 an hour on 2026-12-20, billed by the hour; a spending alert by email at $50 a month, set on the project. A server costs money for as long as it exists, even switched off; only deleting it stops the charges, and OVH offers no hard spending cap. So no server may be forgotten, with safeguards that work independently of each other:

1. **Every server in the project lives at most 12 hours,** whatever made it, and a server's name carries its own, shorter deadline (`calvin-until-20261220T1930Z`). `cargo xtask cloud reap` deletes whatever is past either. Done.
2. **`cargo xtask cloud down`** deletes everything and waits until OVH confirms. Done.
3. **The server deletes itself** at its deadline and when its job ends, with a key that can only list and delete servers in the project. Built 2026-12-20: the start-up script installs `xtask/src/cloud/reaper.sh` as a service, which waits for the deadline in the server's name, then finds the server by name and deletes it, retrying every 5 minutes; a job can run `calvin-reaper now` when it ends. In place on every server since; a server deleted itself with its own key when told to (item 13), and the timer firing at a deadline has not yet been watched.
4. **A scheduled GitHub workflow runs `reap` every 30 minutes,** independent of this computer and of the server, with its own list-and-delete key stored as a GitHub secret: `.github/workflows/cloud-reap.yml`. Built 2026-12-20. **GitHub had not run it on its schedule once in its first 3 hours** (and ran the repository's weekly schedule 5½ hours late on 2026-12-20); GitHub delays or drops scheduled runs at busy times, worst on the hour and half hour, so on 2026-12-21 it moved to 13 and 43 minutes past. David expects it may simply need some hours to get going. **To check:** `cargo xtask cloud status` warns while GitHub has not run it on its schedule within 2 hours, so this is seen every time the servers are looked at; if it never starts, find out why.
4a. **A watchdog on David's PC** (decided by David 2026-12-21), which is always on: Task Scheduler runs `calvin-tools\watchdog\reap.ps1` every 15 minutes, with no window, using a frozen copy of the tool and David's own OVH login; it runs `cloud reap`, logs each pass to `reap.log` and writes the time of each good pass to `last-pass`. It works while David is signed in. `cargo xtask cloud status` shows both watchdogs' last passes and warns when either is stale.
5. **`cargo xtask cloud up [SIZE [HOURS]]`** rents C3-4 (for trials) or C3-64, billed by the hour, Ubuntu 24.04 in US-EAST-VA-1, with a deadline of 4 hours unless asked, 12 at most. It refuses while another server exists, unless a watchdog has passed recently (the PC's within 30 minutes, or the GitHub workflow's, active, within 2 hours), or if OVH's price is above the approved one ($0.10 an hour for C3-4, $1.00 for C3-64). Then it states the price and the most the run can cost and creates the server only after `yes` is typed. A server not ready within 15 minutes is deleted at once. It never locks a server (a lock blocks deletion) and never switches one to monthly billing. The server's start-up script, which holds its key, is never shown in messages. Built 2026-12-20; used for every server rented since.
6. **Before the first C3-64,** a trial on the smallest size proves that each of the self-delete timer, the workflow and `down` deletes a server on its own.
7. **Results in OVH object storage** (decided by David 2026-12-20; container made and tool built the same day, while the trial ran). The container, `calvin-results-` and a random suffix, is Standard class in US-EAST-VA, encrypted on OVH's side, at about $0.008 per GB a month on 2026-12-20 (traffic listed at $0, unit unchecked). A rule on it deletes results after 90 days and unfinished uploads after a day. **No storage key exists:** `cloud up` asks OVH, with David's login, for a link that allows uploading one file, `results/<server name>.tar.gz`, until two hours past the server's deadline, and puts it on the server readable only by root. A link allows only its own file (checked: a link used for another name is refused) and carries no temporary credentials, so it lasts as long as asked (checked: 14 hours). When a job ends, the server packs its results, log and exit code, uploads them, and deletes itself a minute later; if the upload fails, it waits 30 minutes to be copied from over SSH instead. `cloud run` and `cloud fetch` download through a link made the same way, into a folder named after the server; `fetch` with no server left takes the newest stored results. **Status** (David's request, 2026-12-20): every server runs `xtask/src/cloud/status.sh` as a service from start-up, uploading a short status every 5 minutes through a second one-file link, `results/<server name>.status.txt`: the job's stage, the last lines of its log, and time to the deadline. `cargo xtask cloud status` shows it, with nothing connected to the server. In use by real jobs since 2026-12-21.

**The restricted keys** (2026-12-20) are two OVH service accounts, `calvin-reaper` for the GitHub workflow and `calvin-server` for the servers, and one access policy, `calvin-list-delete-servers`, that lets them see the calvin-dev project and list and delete its servers, nothing else. Checked: the server key lists servers, and OVH refuses it creating one and reading the project's billing alerts. David created the accounts and holds their secrets; the workflow's are GitHub secrets, the server's is a file outside the repository.

David chose OVH, the program, the project, the server size and the budget; the safeguards are Claude's proposal, which David approved. Never put a server's address, an email address or a key in the repository.

## 13. Decision log

All decided 2026-12-19.

1. Language: Rust.
2. Approach: alpha-beta search with NNUE evaluation, written from scratch.
3. Names: Calvin (engine), Kira (evaluation), Levy (testing harness), Milton (tablebases), Scruffles (reserved).
4. Training data: self-generated only. No external datasets, networks or tables.
5. Sourcing: no external chess code or data; ideas from published descriptions only. General tooling, a match runner, other engines as opponents, published move counts and the UCI specification are allowed.
6. Clean room is an internal standard, not a public claim.
7. Syzygy tablebases excluded as external data.
8. Kira's trainer: our own, no framework; CPU reference first, then CUDA.
9. Zero knowledge: no hand-written evaluation; rules built in; piece values used by the search are learned too.
10. Major milestone 1: completes a game in real chess software (Cute Chess and Arena).
11. Major milestone 2: a single win against David, rated 1385.
12. Build order: training pipeline before playing strength.
13. Rust standards: exemplar-grade, safe, stable-only.
14. Deviations only with no alternative; each registered in `DEVIATIONS.md` and at the code site.
15. `unsafe` pre-approved in four places: array lookups, shared transposition table, vector inference, GPU binding.
16. In the first three, a measured speed loss qualifies, and "measured" means passing an SPRT match against the safe version.
17. GPU binding quarantined in `kira-cuda`; additional GPL permission for NVIDIA's libraries, scoped to that crate.
18. Testing first-class: tests with every change, coverage gate, hooks, CI enforcement.
19. Community trust is a top priority; all trust practices in section 9 adopted.
20. AI assistance stated at the top of the README.
21. Match runner: fastchess, driven by Levy. Levy never referees.
22. Repository: `calvin`, public, David's personal github.com account, copyright David Moore, GPL-3.0-or-later.
23. This machine as a self-hosted CI runner, own commits only, with safeguards.
24. CUDA Toolkit 12.9 with driver branch 580.
25. Defaults: coverage floors start at 95% and 90%; overflow checks on in shipped builds until measured; develop on Windows with Linux and macOS in CI; AI co-author line on commits.
26. Cloud compute (decided 2026-12-20, was undecided): OVH Public Cloud through OVH's official `ovhcloud` program, project calvin-dev, C3-64 servers by default, a $50-a-month spending alert, no server living over 12 hours. Details in section 12.3.
27. README opening wording approved (section 9.1).
28. Test harness uses standard published opening sets. Training data still starts only from our own generated positions.
29. Precedence: when community trust conflicts with the sourcing rules, trust wins.

Decided 2026-12-19, during build step 1:

30. Commits to this repository use David's private GitHub email address, set in the repository's own git configuration.
31. Windows builds use Microsoft's compiler tools (the Visual Studio Build Tools), which the CUDA toolkit will need later anyway.

Decided 2026-12-20:

32. Test matches start from the published opening set `8moves_v3` (34,700 balanced openings of eight moves, CC0). It is kept in the repository under `openings/`.
33. After the repetition fault, learning started again from random numbers. Decided by David.
34. Kira keeps 64 hidden numbers, and learning rounds make several times as many training games as before, on rented servers. Decided by David 2026-12-21, on the evidence in `results/data-and-size-2026-12-21.txt`.
35. The bigger learning rounds continue from kira-9 (round 11 on), ten rounds to a server job, after two preparations: training is made repeatable on any machine, and a single-round test picks the number of games a round. Decided by David 2026-12-21.
36. Learning rounds make 64,000 games each, the largest size tested, whose gain had not levelled off. Decided by David 2026-12-21, on the evidence in `results/round-size-2026-12-21.txt`.
37. Releases on GitHub at significant milestones, as practice from now on, the first when learning rounds 11 to 20 are done and measured: a version tag, ready-built programs, and release notes with measured results and their error bars (principle 5). Each release's notes and files are shown to David before publishing. Decided by David 2026-12-21. How (David, 2026-12-21): versions follow semantic versioning (MAJOR.MINOR.PATCH), managed by Claude as the project goes; the programs are built by a GitHub workflow, as GitHub's own machines are free for public repositories; the first release adds a short section to the README, and the README gets a full review and update with it; the Lichess bot moves to each release, and its greeting names the version.

Decided by David 2026-12-21, at the decision point after the first night of search tests and the first 63 Lichess games (evidence: `target/exp/DECISION-POINT-2026-12-21.md` and `REPORT-2026-12-21.md`, local; the numbers that matter are repeated here). Each one says what it rests on and how to undo it.

38. **The forced-checkmate test is split in two.** With late move reductions switched off, a search N plies deep must still find every mate in N (the strict test of the core search). With them on, each mate must be found within a fixed bound of extra plies. *Basis:* reductions look at late moves less deeply on purpose, so the strict promise no longer holds for the full search; this is the standard technique, and the strict test still guards the core. *Undo:* if reductions are removed, merge the two tests back into the strict one.
39. **The plain-search comparison test gives its reference search the same check extension** (one more ply when in check), so both must still agree exactly. *Basis:* alpha-beta is proven to give the same score as a full search of the same tree (Knuth and Moore, 1975, from memory); the extension changes the tree, and a reference that extends the same way searches the same tree. *Undo:* if the extension goes, drop it from the reference too.
40. **Order of work: the search before more learning rounds.** Commit the measured search steps (principal variation search, killer moves and history, null move, late move reductions, check extension), each with its tests; release 0.3.0 and move the Lichess bot to it; then new learning rounds, with the new search making the training games. *Basis:* our own measurements, not theory: the steps measured about +300 Elo at 8 s + 0.08 (+315 ± 61 through reductions, +22 ± 15 for the extension), while rounds 15 to 20 gave +20 to +40 or failed. That deeper training games will restart Kira's progress is a hypothesis to test. *Undo:* each step is its own commit and can be reverted alone; a step's commit message carries its match result.
41. **The two-limit time management is committed with the search,** described as safe, not as a gain. *Basis:* a soft limit (start no new depth) and a hard limit (stop now) is the standard design; measured +5.0 ± 6.9 at 10 + 0.1 (6,000 games) and +4.0 ± 15.2 at 60 + 0.6 (1,200 games), no game lost on time. *Undo:* revert its commit.
42. **An outside yardstick.** A short local match series against two or three open-source engines rated near Calvin's level, before and after 0.3.0, so that gains are not measured only against Calvin itself. Allowed as opponents by decision 5; Claude proposes the engines, and David approves each download, which is logged in `PROVENANCE.md`. *Basis:* the rating lists' practice; gains against an engine's own earlier versions tend to overstate gains against others, and on Lichess 0.2.0 has not yet shown the +259 ± 41 its network measured against kira-9. *Undo:* drop the series; nothing in the engine depends on it.
43. **Challenges that arrive while both bot slots are busy are left as they are.** Lichess's reason for every refused accept so far was "The challenge has been canceled": the challenger gave up waiting. *Basis:* judgment; it costs nothing. *Undo:* decline at once while busy, a lichess-bot setting or patch.
44. **Close analysis of a Lichess game uses Lichess's own "Request a computer analysis" button,** clicked by David; Claude reads the result. No outside engine is installed for analysis. *Basis:* our sourcing rule (decision 5 allows outside engines only as opponents), not chess theory; the API cannot request an analysis. *Undo:* a new decision allowing one engine for analysis only, never for training.
45. **Stockfish may analyse Calvin's games, and nothing else** (decided by David 2026-12-21, replacing decision 44's "no outside engine is installed for analysis"; Lichess's own analysis stays available). One outside engine, Stockfish 19 (GPL-3.0, from its official releases, kept outside the repository and logged in `PROVENANCE.md`), judges the moves of Calvin's games, to find and classify its mistakes and the areas they point to. Its evaluations never become training data, never go into the engine, and are never used to tune anything directly; a fix it points to must still be learned or come from search (principle 1). *Basis:* David's wish to review all of 0.3.0's games before making changes; standard practice among engine authors; the limits keep principles 1 and 2 intact. *Undo:* back to decision 44.
46. **The next learning rounds test two lineages side by side** (decided by David 2026-12-21, refining the training step of decision 40). Once the new search generates the training games: lineage A continues from kira-15 as before; lineage B starts again from random numbers, with the new search from its first round. Both are measured against the outside engines (decision 42) as well as against each other, and the stronger becomes the main line. *Background:* each round already trains its network from random weights on the last four rounds' positions (window 4), so what carries over between generations is the games, not the weights; a fresh lineage tests whether games chosen by older, weaker players hold the networks back. *Basis:* our proposal, not established practice; it is cheap (rounds 11 to 20 cost about $0.75) and the search has changed by about 350 Elo. A cheaper middle course, keeping the lineage but re-scoring older positions with the current engine, stays open. *Undo:* continue lineage A alone.

## 14. Open items

None of these blocks build steps 1 to 4.

3. **How far trust's precedence reaches** (section 9): the working reading is harness-side only; confirm with David if a case arises that touches the engine or training.
4. **Coverage floors:** revisit once real code exists.
5. **Overflow checks in shipped builds:** revisit with a measurement.
6. **Exact CUDA 12.9 patch release and driver version:** confirm at trainer design time.
7. **Which vendor intrinsics need `unsafe`:** check official documentation if the vector-inference deviation is ever attempted.
8. **Yardstick for the Stockfish goal** (2.1) is proposed, not agreed. It does not matter for a long time.
9. **Choices made while building step 1, for David to confirm or change:**
   - The minimum supported Rust version is 1.100, the same release the toolchain is pinned to.
   - `Threads` is offered but can only be 1 until build step 6.
   - The option `Random Seed` from build step 1 is gone, because Calvin no longer picks moves at random.
   - `bench` searches positions from our own random games, so no outside positions enter the engine.
   - The self-play check starts from random openings of our own, because Calvin always plays the same from the same position. Strength tests will use a published set, as decided.
   - A position that no game could produce in piece numbers is refused, as is one whose castling or en passant field does not fit the board.
   - Commit messages follow the form in `CONTRIBUTING.md`.
   - The fuzz run is our own seeded one, because the usual Rust fuzzer needs a nightly compiler and third-party code.
   - The wording of the additional permission for `kira-cuda` (5.3) waits until that crate exists.
11. **Finishing won endgames** is better but not solved. If more rounds do not cure it: start some training games from endgames, or build Milton. *2026-12-21:* the game review found that Calvin recognises won endings in about 99% of moves against other engines; its advantages are lost earlier, in the middlegame (`results/game-review-2026-12-21/own-analysis.md`). The proposal there is to lower this item's priority unless the bare-king checks of the learning rounds get worse.
10. **Checks from section 7.5 that wait for the code they check:** thread sanitiser (multi-threaded search, build step 6). Mutation testing needs a tool that is not installed yet.
12. **Notes against published research, recorded 2026-12-20 at David's request, to take up or drop when the time comes.** Written from memory, not from sources looked up that day: check names, years and claims before quoting any of them, and log any source actually read in `PROVENANCE.md`. Reading papers and articles is allowed (5.1); reading other engines' code is not.
    - **Time management** (the 2026-12-20 fix):
      - Using the best move from an unfinished depth is standard practice, and safe for the reason in the code: the previous best move is searched first.
      - Not starting a depth that will not finish is a standard idea; engines usually predict it from the last depth, as Calvin does.
      - Most engines keep two limits, a soft one (start no new depth after it) and a hard one (stop now). Calvin folds them into one limit plus the prediction.
      - The usual published guess for moves still to play is 30 to 40; Calvin uses 30.
      - Calvin's depths take about 5 times as long as the one before; strong engines are nearer 2, thanks to pruning. Measure `GROWTH` again after build step 5.
      - Not done yet, and the obvious next step: spend less time when the best move stays the same depth after depth, and more when the score drops suddenly. Add one piece at a time, each gated by a match.
      - Usual early reference, unchecked: Robert Hyatt's articles on using search time, 1980s; the Chess Programming Wiki summarises the practice.
      - Open: on a clock with no increment, each move may still take a fifteenth of whatever is left, so nothing in the code guarantees a minimum late in a very long game. Measured in the 6-second test games: the least Calvin had left was 0.019 seconds, after 185 moves, and it lost no game on time in 800. Scaled to five minutes that is about a second. With no increment every scheme runs out eventually; revisit if games are lost on time.
    - **Repetition** (the fix in build step 4):
      - The problem is known as the graph history interaction: a remembered score depends on how the position was reached, and the table does not record that. Identified in the mid-1980s; a full solution was published by Breuker and others in the 1990s (unchecked). Most engines accept a cheap partial fix, because the full one costs speed.
      - Calvin's fix is one such partial fix: positions that already came up in the game are remembered separately. It can still happen within the search itself. The gain was measured (+11 ± 7 Elo, far fewer leads drawn); what is left of the problem was not.
      - The variants that did worse, which threw remembered scores away more broadly, fit what is known.
      - Revisit if strong positions still end in repetition draws, or when the search changes in build step 5.
    - **Fading results in training:**
      - Mixing the game's result with the search's score is standard practice for this kind of network.
      - Letting the result count for less far from the end of the game follows research on learning from delayed outcomes: Sutton's TD(λ), 1988; KnightCap's TDLeaf(λ) applied it to chess from its own games, 1998 (both unchecked).
      - Calvin's rate of 0.998 a move and its +42 ± 19 Elo are our own. Revisit the rate when the network or the amount of data changes.
    - **Finishing won endgames:**
      - Expected for an engine that learns everything from its own games: chasing a bare king gives it little to learn from.
      - Published remedies: endgame tables (Milton), training games started from endgames, more training. Training games from endgames is already queued.
    - **Nothing here calls for a change of course.**
13. **Cloud tooling still to try** (section 12.3). *Update 2026-12-21:* `cloud up`, `run`, `fetch` and `status` have run every server job since, about fifteen servers in all, each deleted when its job ended; still not seen are the self-delete timer firing at a deadline and a deletion by the GitHub workflow. The lessons for the next version of the tooling are item 16. The original note: the trial on the smallest size, which proves each safeguard deletes a server on its own, before the first C3-64. Running jobs is built (2026-12-20) but not yet tried on a real server: `cargo xtask cloud run FOLDER` copies a folder with a `job.sh` to the server over SSH, starts it so that it outlives the connection, shows the end of its log once a minute, then copies its `results` folder and log back and deletes the server; `cloud fetch FOLDER` resumes the waiting. With object storage (safeguard 7), a finished job's results are kept even if this computer is off. **The trial so far** (2026-12-21): server 1 (C3-4) ran a job, its results came back and `down` deleted it; it showed a job start that held the connection open, since fixed. Server 2 deleted itself with its own key when told to over SSH; its timer firing at the deadline was not waited for. David then called the first C3-64 test job a production trial, with the rest rerun afterwards: the timer at the deadline, deletion by the GitHub workflow (whose schedule had not fired at all in its first 90 minutes; the repository's weekly schedule ran 5½ hours late on 2026-12-20), and whatever the production trial does not show of the job start, storage and status. **Before it, two test jobs of about 5 minutes each** (David, 2026-12-20), which also serve as timing benchmarks, to catch problems cheaply before a run of 1 to 2 hours. **The first real job** (David, 2026-12-20), after the C3-4 trial: the whole 2026-12-20 experiment again from the start on a C3-64, from the extra training games through training, the matches at 10,000 positions a move, the endgame checks and the equal-time matches, timing every stage. It gives timing data for planning; a check that the server reproduces this computer's results, since game generation and training are repeatable from their seeds and the 10,000-position matches should be too; and clean equal-time matches, two of whose local runs shared this computer with builds. Both engines of a match play on the same server, so its different processor does not make the comparison unfair. The OVH program is installed outside the repository, in `calvin-tools`; `cloud` tasks find it on the `PATH` or through the `OVHCLOUD` variable.
14. **A Lichess bot, once the cloud tooling is finished** (David's idea, 2026-12-20): the latest Calvin playing on Lichess around the clock, every game recorded, the records published on GitHub as they come, and Claude reviewing them now and then for anything interesting. **Decided by David, 2026-12-21:**
    - **Where:** this computer, which David leaves on at all times; the bot is paused or stopped when the computer is needed for measurements.
    - **Connector:** the open-source lichess-bot program, as general tooling outside the engine (5.2). It needs Python and its packages installed here, with David's OK first.
    - **Records:** the public repository [calvin-archives](https://github.com/kunwon1/calvin-archives) (named by David, CC0, created 2026-12-21), Lichess games in `lichess/<version>/<year>-<month>.pgn`, the build by start time from `lichess/versions.txt`, aborted games left out, and a summary table in its README. Task Scheduler runs `calvin-tools\archives\publish.ps1` daily at 03:30 local time, which adds the day's games and pushes them: David's standing OK, for that repository only and data only. **On every switch of the bot to a new build, add a line to `versions.txt`**, so its games are filed under the right version. Calvin's README links to it.
    - **Two aborted games in the first 15** (zaplessen, MilanBot, both 2026-12-21, "Abandoned"): lichess-bot's fixed 10-second first move was the suspect; it was cut to 2 seconds by a local patch (noted in the bot's settings), and no such abort has been seen since.
    - **Games:** it challenges other bots on its own and accepts challenges from people and bots, rated, at blitz and rapid; casual only while testing, as Lichess advises. Testing ended and rated play began on 2026-12-21, at David's word. To find games sooner (David, 2026-12-21): it waits 1 minute after a game before challenging, the least allowed, and challenges bots rated 1200 to 2600 until its rating settles after 20 to 30 rated games, then bots within 300 of its own rating. lichess-bot's own 60 seconds between challenges stays: Lichess rate-limits, without saying how much. The switch to bots within 300 of its own rating was made on 2026-12-21 at David's word ("stop beating up on 1550-rated bots"), after 60-odd rated games; challenges it receives are still accepted at any rating, so people of every strength can play it. Challenges from people often came while it was playing a bot, waited in its queue and were given up (David saw many that never became games), so from 2026-12-21 it plays two games at once, one slot kept for people, people served first; it also accepts bullet when offered. lichess-bot now keeps its whole log in `lichess-bot.log`. Its settings keep a block list, declined both ways: berrycow2 (David, 2026-12-21: it kept abandoning games, leaving Calvin to wait for it to lose on time). The bot waits 60 seconds for an opponent's first move before aborting a game (David, 2026-12-21; was lichess-bot's default of 30, which aborted two games against slow-starting bots). Challenges it receives while both slots are busy are usually withdrawn by their senders before they can be accepted (decision 43).
    - **Lichess's rules, read 2026-12-21:** the Bot API "allows engine play"; the Fair Play page's rules grid says engines are allowed in "any game I play with the Bot API"; a bot account must have played no game before its upgrade, which cannot be undone; bots play only challenge games (no pools or tournaments) and no UltraBullet; the Terms forbid more than one account "barring specific circumstances", and more than about three in any case. A bot account is plainly such a circumstance by the API's own documentation, but the Terms do not name it; ask Lichess first if in doubt.
    - **Account:** a fresh Lichess account, upgraded to a bot account (one that has played no games), and its token, all made by David; the token stays in a file outside the repository.
    - **On the README, prominently** (David, 2026-12-20): how Calvin improves over time in its Lichess games, such as its rating across engine versions, stated modestly and with error bars (principle 5). The README's opening wording is decision 27, so any change to it goes to David first.
    - **Then a full update pass on the README.**
15. **The bigger learning rounds** (decision 35, 2026-12-21), in this order:
    1. **Done 2026-12-21, checked on a server.** **Repeatable training:** Kira's trainer computes `exp`, `ln_1p` and `powf` itself, from the basic arithmetic that every machine rounds the same way, instead of taking them from the operating system's maths library, so a network trained on a server can be checked here exactly. (Batches are already split into a fixed six parts.)
    2. **Done 2026-12-21** (rounds 11 to 20 ran this way). **Levy as a cloud job:** the job carries the source, the networks and the last three rounds' data, and brings back new networks, round reports and data.
    3. **Done 2026-12-21:** see "How many games a round" in 2.4; it had not levelled off by 64,000. **How many games a round** (David's request: find where the gain levels off): 64,000 games by kira-9 in one go; networks trained as a real round would, on rounds 8 to 10 plus the first 6,000, 12,000, 24,000, 48,000 or all 64,000 of them; each plays 2,000 games against kira-9 at 10,000 positions a move and finishes endgames, the largest also at equal time. Estimate: 20 minutes on a C3-64, about $0.30.
    4. **Done 2026-12-21:** kira-10 to kira-15 kept; kira-15 is in 0.2.0 and 0.3.0. **Ten rounds from kira-9** at 64,000 games a round (decision 36), as one job; then compare the best with kira-9 at equal positions and equal time before the next ten.
    - Kept apart, each tested on its own: training games started from endgames (11), and time management in real games (the first Lichess game left a third of its clock unused).
16. **Lessons from the remote test runs, for the harness** (recorded 2026-12-21 at David's request, after the time-management SPRTs and the outside-yardstick runs against Lynx and Blunder). Each is a change to make to Levy or `cargo xtask cloud` before the next such run, so a script does what was done by hand that day:
    - **Matches against other engines are a task of their own** (a gauntlet: our builds against a list of opponents, one match per pairing), not a job script written for the day. Opponents are listed in one file with name, download address, fingerprint and program path, and every download is checked against its fingerprint.
    - **Check every opponent before any match:** start it, send `uci` and wait patiently (Blunder 8.0.0 spends seconds building tables at start; a check that sent `isready` and `quit` at once wrongly failed it), then `isready`. Refuse or repair what the match runner will not accept: Lynx announces check options with a default of `False`, which fastchess rejects, so its output is lower-cased on the way through.
    - **Programs built for other machines can fail on ours:** MinimalChess 0.4.1 and 0.5 (.NET 5) need an older libssl than Ubuntu 24.04 has, and never started. The check above catches this; choose opponents that run on the server's system, or say what they need before approval.
    - **Play other engines at the time control their rating comes from.** At 30 s + 0.3 Lynx's own time management, built for longer games, spent about a tenth of a second a move and lost 200 to 0; at CCRL's 2 min + 1 s it played normally. Before a run, look at a few moves' times on both sides.
    - **One failed pairing must not end the job:** a missing result made the summary step fail and, under `set -e` and `pipefail`, stopped everything after 38 minutes. Each pairing's summary may be empty; the job goes on and reports it.
    - **Results must outlive the server:** a job's results come back only when it ends, so a deadline reached mid-run loses everything. Store each finished pairing (or each finished round) in object storage as it ends, and let `fetch` gather them.
    - **Launch only in a way that survives the shell:** a launch started with `&` from a short-lived shell died after creating a server, leaving it half set up (deleted by hand within minutes). Its log file was then shared with the next launch, whose own lines overwrote and mixed with it, and a script that waited for a line in that log was fooled twice. Each launch gets its own log, and anything that waits for a job waits on `cloud status` or the job's stored exit code, never on text in a log.
    - **Look at a running job without stopping it:** `cloud peek` (to write) to show each pairing's score so far, its time losses and the moves' times, instead of reading files over SSH by hand.
    - **Estimate time from the slowest pairings:** games against strong opponents run longer; the first Lynx estimate was about 2¾ hours, the run took about 2 hours 50 minutes over two servers. Set the deadline at about twice the estimate; we pay only for the time used.
17. **Passed pawns, to investigate in the next cycle of network training** (David, 2026-12-21). Within principle 1 this means finding out what Kira has learned about passed pawns and whether its training games teach enough of it, never adding a hand-written term. Calvin's first Lichess game was decided by the opponent's passed a-pawn, which Calvin did not see coming. Ways to look, to choose from then: compare the network's scores for pairs of our own positions that differ only in whether a pawn is passed; count how often the training games reach endings with passed pawns and how those end; and read lost Lichess games for passed pawns Calvin misjudged.
18. **Compute as a commodity: distributed testing and training** (David, 2026-12-21: once the remote job runners are tightened up, item 16, generalise that work so that installing an app on another PC lets its idle time go to testing and training, along the lines of Stockfish's fishtest). Notes for when it is taken up, Claude's proposals, not decided:
    - **What exists:** section 8 already plans a standard OpenBench instance "once results are published or more machines join", and build step 6 names OpenBench. OpenBench (open source, used by many engines) does distributed SPRT testing; fishtest is Stockfish's own. Using either as tooling is allowed (decision 5). The first question is whether OpenBench covers testing well enough, leaving only training work (game generation for learning rounds) to build ourselves.
    - **What makes it possible already:** game generation and training give the same bits on any machine from the same seeds (item 15.1), so work done elsewhere can be checked by repeating a sample of it here, and a wrong or dishonest result can be caught.
    - **What it needs:** a small coordinator that hands out work units (a block of games to play, or a match slice) and collects results; a worker app for Windows and Linux that runs only when the PC is idle, limits its share of the processor, and can be stopped at once; signed work and signed builds, so a worker only runs code from this repository; and a running record of what each machine did.
    - **Safety first:** a worker runs our engine on someone's PC, so it must not be able to run anything else, and any helper machines that are not David's need their owners' clear agreement and an easy way to leave.
19. **Chess variants, starting with Chess960** (David, 2026-12-21). Notes for when it is taken up, Claude's proposals, not decided:
    - **Chess960 first.** Section 10 already lists `UCI_Chess960` as a later option. It needs castling from any start (king and rook on any files), the castling notation chess programs expect for it, position text that says which rooks may castle, and move-count tests from published Chess960 positions (allowed in tests, like the standard ones). Kira can play it as it is, since the pieces move the same.
    - **It may also help learning:** 960 starting positions give training games far more variety than the one standard start, with no outside data. Worth a measured trial on standard chess too.
    - **On Lichess** the bot could accept Chess960 challenges, and CCRL keeps a Chess960 list (FRC) for later measurement.
    - **Other variants** (crazyhouse, three-check, atomic, king of the hill and others) change the rules, so each needs its own rules code and almost certainly its own network trained from its own games. Choose by interest and by which ones Lichess bots play.
20. **A research round on features worth adding** (David, 2026-12-21): survey what else would make Calvin more interesting or useful, such as analysis features, playing styles, handicap levels, teaching aids, or new ideas from published research, and bring a ranked list with costs and how each fits the five principles. Not started.
    - **Candidates noted so far, for that round to weigh:**
      - **A self-generated opening book** (David, 2026-12-21; *not needed now*). A book built by Calvin itself, from its own games or by searching openings deeply ahead of time, never from outside games or books; an outside book would break principle 2. The 2026-12-21 game review found the opening to be Calvin's strongest phase (0.69 blunders per 100 moves, against 2.05 in the middlegame), so a book would gain little for now. Self-generated endgame tablebases are already named as Milton.
21. **Time losses in games without increment** (David, 2026-12-21: on the agenda). In game Cc5eV7oC on Lichess (10 min + 0, uSunfish), Calvin had a new queen against a bare king, ran out of time on move 128, and drew only because the opponent could not mate. With no increment, each move costs about 0.15 to 0.2 seconds between Lichess and the bot however fast Calvin answers; its last 7.8 seconds went in about 25 moves, and lichess-bot's 2-second margin lasted about ten. The open question from item 12 ("revisit if games are lost on time") is now answered. Proposal: with no increment, the budget counts a fixed cost per move (the `Move Overhead`) for each of the moves still expected and keeps that in reserve, so the clock never falls below what the remaining moves need; tested by a local match at a no-increment time control, with a test that a long game at 10 + 0 with a per-move delay does not run out. The alternative is for the bot to decline games without increment; not yet decided.
22. **Measure every kept network broadly** (David, 2026-12-21: "track as many feasibly relevant measures as possible if we're going to instrument it anyway"). The proposed set is in `results/game-review-2026-12-21/own-analysis.md`, recommendation 1: strength, accuracy, kinds of blunder, conversion and defence, judgement on a fixed set of saved positions, endgames and draws, clock, search and training. It is built as the harness task of recommendation 6 (with item 16), and run for every release and every network a lineage keeps (decision 46). Stockfish only judges (decision 45); none of it feeds training.

## Appendix A. Alternatives considered

### Languages

- **C++** is the default in the field. Its main advantage is easy reuse of existing engine code, which our sourcing rules exclude.
- **Zig** is viable but has no top-tier engine and is pre-1.0.
- **Esoteric languages:** a 2026 study (Acher and Jézéquel) had coding agents build 34 chess engines in 17 languages including COBOL, LaTeX and Brainfuck. They all work, but language still decides performance.
- **Why Rust:** proven at the top (Reckless, Viridithas and Monty are Rust); the same machine code as C++ in the hot paths; one language for engine, data tooling and trainer; simple build and CI tooling.

### Approaches

- **Fork an existing engine.** Day-one parity, but excluded by the sourcing rules, unrankable as an original engine, and Stockfish's own testing has already mined it.
- **Tree search with a large network on GPU (the AlphaZero and Lc0 style).** Plays differently from Stockfish, but Lc0 has years of distributed training behind it, and the networks are too large for this machine's GPU.
- **Research bets on top of the chosen approach**, kept as later options, all long shots:
  - a fast network at the leaves plus a larger one consulted sparingly near the root;
  - learned models replacing hand-shaped search formulas;
  - new evaluation inputs and training targets, where small projects have led before;
  - distilling a search-free model as a move-ordering teacher.

### Match runners

| Runner | Standing | Notes |
|---|---|---|
| **fastchess** (chosen) | Match manager for Stockfish's testing network, per its wiki | MIT-licensed; built for many concurrent short games |
| **cutechess-cli** | The long-standing reference | More timing overhead at very short time controls; upstream maintenance looked slow in 2026, not confirmed from the repository |
| **c-chess-cli** | Smaller, used by some engine authors | Maintenance status not checked |

## Sources

- [Stockfish claims its 19th TCEC title, defeating Reckless](https://www.chessdom.com/stockfish-claims-its-19th-tcec-title-defeating-reckless-in-the-superfinal/) · [Reckless breaks a duopoly](https://www.chessdom.com/reckless-breaks-a-duopoly-in-a-historic-computer-chess-shake-up/)
- [Stockfish 18 release](https://stockfishchess.org/blog/2026/stockfish-18/) · [Stockfish 19 release](https://stockfishchess.org/blog/2026/stockfish-19/)
- [Reckless repository](https://github.com/codedeliveryservice/Reckless) · [Reckless 0.5.0 notes](https://chessengines.blogspot.com/2024/02/chess-engine-reckless-050.html) · [Monty](https://github.com/jw1912/monty)
- [Fishtest wiki: running fastchess](https://official-stockfish.github.io/docs/fishtest-wiki/Running-Fastchess.html) · [fastchess repository](https://github.com/Disservin/fastchess) · [Chess Programming Wiki: fastchess](https://chessprogramming.org/Fast-chess)
- [OpenBench overview](https://github.com/AndyGrant/OpenBench/wiki/Overview) · [Engine testing guide](https://dannyhammer.github.io/engine-testing-guide/print.html)
- [NVIDIA: GPU architecture support for CUDA developers](https://developer.nvidia.com/blog/navigating-gpu-architecture-support-a-guide-for-nvidia-cuda-developers) · [Tom's Hardware: CUDA dropping Pascal](https://www.tomshardware.com/pc-components/gpus/nvidia-to-drop-cuda-support-for-maxwell-pascal-and-volta-gpus-with-the-next-major-toolkit-release) · [Tom's Hardware: the 580 driver branch](https://www.tomshardware.com/pc-components/gpu-drivers/nvidia-to-axe-maxwell-pascal-and-volta-gpus-with-end-of-driver-support-580-series-drivers-will-be-the-last-to-support-gtx-900-and-1000-cards)
- [std::simd documentation (nightly-only)](https://doc.rust-lang.org/std/simd/index.html) · [std::arch documentation](https://doc.rust-lang.org/std/arch/) · [Rust 1.85.0 (2024 edition)](https://blog.rust-lang.org/2025/02/20/Rust-1.85.0/)
- [Arena Chess GUI (AUR package, upstream playwitharena.de)](https://aur.archlinux.org/packages/arena-chess-gui)
- [Do programming languages still matter to your AI coding agent teammate? (arXiv 2606.13763)](https://arxiv.org/pdf/2606.13763)
- [Chessformer (arXiv 2605.19091)](https://arxiv.org/html/2605.19091) · [Grandmaster-level chess without search (arXiv 2402.04494)](https://arxiv.org/html/2402.04494v2)
