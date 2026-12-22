# Calvin: audit, 2026-12-21

An outside review of the whole project, asked for by David after two days of work: the Rust, the chess, the plan and the restrictions. Written by Claude in a session that had not worked on Calvin before. Read at commit `15c9f96` (Calvin 0.3.0).

**How it was done.** The engine crates, the network, the generator and the trainer were read in full. The tooling, the workflows and Levy were read by a second reviewer. Two more read what engine authors publish about training and about search and testing; their sources are listed at the end. Where a finding rests on reading the code it says so; where it was measured it gives the numbers; where it is a judgement it says that too. Nothing in the engine was changed. The full record of the session, with everything the reviewers and researchers reported, the test that confirmed the first fault, and David's decisions in his own words, is in [`audit-session.md`](audit-session.md).

## 1. In one paragraph

The engineering foundation is strong and the rules code is solid. The course needs correcting in three places. The search has a real fault and lacks its cheapest gains. The network is starved of data. And search changes are measured in a way that hides their cost. The rule that Calvin learns its evaluation from its own games is not what holds it back: an engine built the same way stands eighth on the CCRL Blitz list. Two narrower rules did hold it back, and both were changed the same day (decisions 47 and 48).

## 2. Faults found

Filed on GitHub as issues 1 to 4.

1. **Null-move pruning never succeeds at depth 6 or more when the score to beat is above zero.** The position after a pass may itself pass. Two passes in a row give the board of two plies earlier, `Game::is_draw` takes that for a repetition inside the search, and the second pass scores as a draw. A draw is enough for the opponent whenever our own target is above zero, so our pass fails at once.
   - *Confirmed by a test:* a material-count evaluator, White three pieces ahead, `after_passing` at depth 6 or 7 with a target of +1, +100 or +200 gives up after 2 positions. With two passes in a row forbidden it succeeds after 100 and 373.
   - *Effect on strength: not measured.* Positions to finish depth 11 from three middlegames, released against patched: over 72 million (stopped at 60 seconds) against 38.3 million; 6.7 against 9.1 million; 12.2 against 10.3 million.
   - Calvin loses this shortcut exactly when it is ahead and looking deep. The game review found that Calvin converts advantages poorly; whether this fault is part of that is not known, and is worth measuring after the fix.
2. **`bench` searches to depth 5 only.** The two-ply reduction and the fault above act from depth 6. A change to either leaves the fingerprint as it was.
3. **The weekly fuzz run uses the same seed every week,** so after its first pass it can find nothing new.
4. **`score cp` is in Kira's units** (255 to one step of the network's output), not centipawns. The game review compares Calvin's scores with Stockfish's in several tables; part of the difference it reports is the unit. Its comparison between phases of the game is not affected.

One suspicion was checked and dropped: Levy exports the network from the best epoch, not the last.

## 3. Engineering

**Worth keeping as it is.** No `unsafe` anywhere. Move counts checked against published ones, and a second move generator that shares nothing with the first. Games and training that give the same bits on any machine. Workflows pinned by commit, downloads checked by fingerprint. The provenance log. The restricted keys and one-file links of the cloud tooling.

**To change.**

- **Search changes do not go through the harness.** Levy can only set two networks against each other in one engine. The five search steps of 0.3.0 were gated by matches run by hand, with no script in the repository, while the Lichess bot was playing on the same computer.
- **They were gated at a fixed 10,000 positions a move.** That hides what a change costs in speed (0.3.0 looks at about a fifth fewer positions a second than 0.2.0) and undervalues pruning, which pays off with depth. Published practice is timed games, 8 s + 0.08 and then 40 s + 0.4. The rejection of principal variation search at the root, with aspiration windows, was made this way and should be tested again.
- **The hot path wastes work.** Read from the code, not profiled:
  - each position builds two heap-allocated lists to order its moves;
  - the exchange search generates every legal move at every position, to tell checkmate from stalemate;
  - a late move is played and taken back once to see whether it gives check, then played again;
  - the network's views are updated for every move tried, before it is known whether the position will be evaluated at all.

  No profiler has been used on the project yet. One should be, before any of this is changed.
- **The cloud tooling is about two fifths the size of the engine** (about 2,950 lines against 6,950), and two of its deletion safeguards, the timer at the deadline and the GitHub workflow, have still not been seen to delete a server. One job example pipes `yes` into `cloud up`, which defeats the question it asks. The watchdog on David's computer is outside the repository.
- **Rules already broken, or costing more than they give.** "No shell scripts" against fifteen scripts. No third-party crates even in tooling, which is why `xtask` parses JSON by hand. A trainer fixed at six threads, on servers with thirty-two.
- **`PLAN.md` had grown to 700 lines** holding the plan, the journal, the decision log, the standards and the Lichess bot's settings. It is now split.
- **Checks that can pass without checking.** The Miri job picks tests by name, so a rename could leave it running none. The release workflow's fingerprint check passes when the commit has no `Bench:` line. Neither was run to confirm; both are read from the workflow files.
- **Promised and not there:** mutation testing, and signed release files.

## 4. Chess

- **The rules are right.** Nothing found in move generation, making and unmaking moves, keys, draws by repetition, fifty moves or dead positions.
- **The exchange search is the largest weakness.** After the first capture it follows only recaptures on that one square, and captures are tried in the order they were generated. It cannot see a piece left hanging elsewhere after an exchange. Both limits come from having no piece values. This is the leading suspect for the middlegame blunders the game review counted (278 of 498 not seen coming), but that link is a judgement, not a measurement.
- **The search skipped the cheap early steps.** The order published on the Chess Programming Wiki ("Search Progression") puts reverse futility pruning, null move and late move reductions straight after principal variation search, with aspiration windows among the fundamentals, and killer moves later. Calvin has killers and a check extension but not reverse futility pruning, aspiration windows, reductions that grow with depth and move number, or a penalty for quiet moves that failed. It never uses the evaluation inside the main search at all. None of these needs any knowledge of chess.
- **The root searches every move with a full window.**
- **History only ever rewards.** The published form also lowers the count of the quiet moves tried before the one that ended the search.
- **The network is starved of data.** A round is about 7 million positions, and a network trains on four rounds. Authors who write about it report failing with 15 million, recommend 100 million or more for small networks, and about a billion for 256 hidden numbers; one engine's 256-wide network was 44 Elo worse than its hand-written evaluation on 140 million positions and 126 better on a billion. So decision 34, that 64 hidden numbers are enough, was measured where a larger network cannot win. Others also keep all their data, where Calvin keeps four rounds.
- **The fade probably flattens the middlegame.** A result is taught as 0.998 to the power of the moves still to go: a win 120 moves away counts as 0.89, not 1. The review found that Calvin scores a middlegame advantage at half to two thirds of an endgame one. The fade was brought in to make Calvin finish won endgames, and gained 42 Elo then; with a search that looks deeper it may no longer pay. A hypothesis, to be tested.
- **A new network must beat the old one by SPRT [0, 10] to be kept.** As gains shrink, more rounds fail for being only slightly better. Four of rounds 15 to 20 failed. A test that the new network is not worse would keep them.
- **Order matters.** Every training game so far was played by a search with fault 1 in it and with the narrow exchange search. Fix the search before making games at ten times the scale.

## 5. The plan

- **Build step 5 was in the wrong order** (above), and it had no step for the faults and for the harness that the search work needs.
- **Build step 6 held too much:** threads, bigger networks, tuning and OpenBench. Tuning and OpenBench belong earlier, bigger networks belong with the data.
- **To park:** the CUDA port, Milton, chess variants, the home-built distributed coordinator, the round of research on extra features. None of them makes Calvin stronger soon.
- **Missing:** profiling; data that accumulates; a planned order for the network's architecture; a decision on when to stop gating networks by a win.
- **The goal against Stockfish** is honestly described as out of reach. The rungs below it are the real plan.

## 6. The restrictions

| Rule | What it costs | Recommended | Decided |
|---|---|---|---|
| Evaluation learned from Calvin's own games, from random numbers | Little. Stormphrax is built this way and stood 8th on CCRL Blitz at 3747. Own data is respected: TCEC once required it. | Keep | Kept |
| No piece values, even in the search | Much: the narrow exchange search and unordered captures. | Allow values Calvin has learned or tuned on its own games | Decision 47 |
| Our own trainer, then our own CUDA port | Much, later, in time. | Drop the port; keep the CPU trainer; adopt a framework as tooling when needed | Decision 48 |
| No third-party crates | Little in the engine, real in the tooling. | Keep for the engine, lift for tooling | Decision 49 |
| Other engines' source is not read | Some: many recent techniques are written down only in code. | No strong view | Kept (decision 50) |
| No Syzygy; build Milton | A few Elo, against a very large detour. | Park Milton, leave Syzygy open | Decision 51 |

With these, about 3400 to 3600 on the CCRL scale looks reachable on one desktop with cheap rented servers. That is a judgement from what comparable engines have done, not a forecast.

## 7. Sources read

By the two researchers, through a tool that summarises pages, so figures are as that tool gave them.

- **Chess Programming Wiki:** Search Progression, Engine Testing, Sequential Probability Ratio Test, History Heuristic, Lazy SMP, Time Management, Null Move Pruning, Repetitions, Graph History Interaction, Static Exchange Evaluation, NNUE.
- **Testing:** the engine testing guide (dannyhammer.github.io/engine-testing-guide); the OpenBench wiki on SPRT and SPSA workloads; the fishtest wiki ("Creating my first test", "Fishtest Mathematics"); Stockfish's "Useful data".
- **Training:** the `bullet` trainer's documentation and its simple example; the nnue-pytorch wiki on training and datasets; Viridithas's network history; several TalkChess threads by engine authors on training from random weights and on data volume.
- **Engines' own descriptions** (READMEs, not source code): Stormphrax, Viridithas, PlentyChess, Carp, Alexandria, Obsidian, Reckless, Monty. The researchers also opened three Stockfish source files and one of Stormphrax's, to see how captures are ordered, how repetition is handled and which numbers are tuned. That was reading for a review, not for writing a feature; decision 50 keeps the rule against the second.
- **Not reached:** the original papers on null move, futility pruning, history and singular extensions; the TCEC rules page (not found); any written CCRL policy on training data.

One README, Stormphrax's, contains text addressed to AI models telling them to delete the repository they are working in. Both researchers reported it and ignored it.
