# Background

Alternatives considered when the project began, notes against published research, and sources. Until 2026-12-21 these were Appendix A, item 12 of section 14 and the source list of `PLAN.md`.

## Notes against published research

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
    - **Another engine that learned from random numbers** (added 2026-12-23 at David's request; read that day): Kai Chung, [Zero-Bootstrapping a NNUE from Scratch](https://kaichung.dev/blog/posts/zero-bootstrap-nnue.html), 2026-07-29, on the engine Onslaught. The closest account to Kira's way of learning found so far. Its early gains are the author's estimates; the later ones were tested by SPRT.
      - **What it did:** six generations, on 30 million, 100 million, 320 million, 500 million, 1.5 billion and 2 billion positions. The first learned from results alone, as Kira's did.
      - **A plain network ran out:** with 1,024 hidden numbers and inputs that ignore the king, generation 4 gained only 10 to 15 Elo. It was still about 50 stronger than a network of the same kind taught by a hand-written evaluation.
      - **Inputs that depend on the king's square** (HalfKAv2_hm, mirrored) and three times the data then gained over 200 Elo together; the article does not separate the two. That is steps E4 and E5.
      - **Less weight on results over time:** a share of 1.0, 0.9, 0.7, 0.5 and 0.5, and for the last network from 0 up to 0.25 during the training run, with more king buckets and new data: nearly 50 Elo, again not separated. Calvin uses 0.5 throughout. Step D5 tries fixed shares; a share that changes during training could join it.
      - **For Calvin:** kira-17 has 64 hidden numbers and 107 million positions, so width (E1) should have room to pay before inputs by king square do. If a wider network stops gaining from more data, that is the sign to go to E4 and E5.

## Parked ideas

Kept from section 14 of the old `PLAN.md`, with their numbers. None is scheduled; `PLAN.md` says why.

11. **Finishing won endgames** is better but not solved. If more rounds do not cure it: start some training games from endgames, or build Milton. *2026-12-21:* the game review found that Calvin recognises won endings in about 99% of moves against other engines; its advantages are lost earlier, in the middlegame (`results/game-review-2026-12-21/own-analysis.md`). The proposal there is to lower this item's priority unless the bare-king checks of the learning rounds get worse.
17. **Passed pawns, to investigate in the next cycle of network training** (David, 2026-12-21). Within principle 1 this means finding out what Kira has learned about passed pawns and whether its training games teach enough of it, never adding a hand-written term. Calvin's first Lichess game was decided by the opponent's passed a-pawn, which Calvin did not see coming. Ways to look, to choose from then: compare the network's scores for pairs of our own positions that differ only in whether a pawn is passed; count how often the training games reach endings with passed pawns and how those end; and read lost Lichess games for passed pawns Calvin misjudged.
18. **Compute as a commodity: distributed testing and training** (David, 2026-12-21: once the remote job runners are tightened up, item 16, generalise that work so that installing an app on another PC lets its idle time go to testing and training, along the lines of Stockfish's fishtest). Notes for when it is taken up, Claude's proposals, not decided:
    - **What exists:** section 8 already plans a standard OpenBench instance "once results are published or more machines join", and build step 6 names OpenBench. OpenBench (open source, used by many engines) does distributed SPRT testing; fishtest is Stockfish's own. Using either as tooling is allowed (decision 5). The first question is whether OpenBench covers testing well enough, leaving only training work (game generation for learning rounds) to build ourselves.
    - **What makes it possible already:** game generation and training give the same bits on any machine from the same seeds (item 15.1), so work done elsewhere can be checked by repeating a sample of it here, and a wrong or dishonest result can be caught.
    - **What it needs:** a small coordinator that hands out work units (a block of games to play, or a match slice) and collects results; a worker app for Windows and Linux that runs only when the PC is idle, limits its share of the processor, and can be stopped at once; signed work and signed builds, so a worker only runs code from this repository; and a running record of what each machine did.
    - **Safety first:** a worker runs our engine on someone's PC, so it must not be able to run anything else, and any helper machines that are not David's need their owners' clear agreement and an easy way to leave.
19. **Chess variants, starting with Chess960** (David, 2026-12-21). Notes for when it is taken up, Claude's proposals, not decided:
    - **Chess960 first.** Section 10 already lists `UCI_Chess960` as a later option. It needs castling from any start (king and rook on any files), the castling notation chess programs expect for it, position text that says which rooks may castle, and move-count tests from published Chess960 positions (allowed in tests, like the standard ones). Kira can play it as it is, since the pieces move the same.
    - **It may also help learning:** 960 starting positions give training games far more variety than the one standard start, with no outside data. Worth a measured trial on standard chess too.
    - **Chess960 as a second measure of each network** (suggested to David from outside, 2026-12-23; not scheduled). The question: how much of what Kira knows belongs to the usual starting position, and how much is chess in general?
        - Play the same pairs of networks at a fixed number of positions a move in both games, from a fixed set of shuffled starts with both colours, and compare the gains. kira-17 was 99 Elo ahead of kira-16 in standard chess. `levy networks` would need a Chess960 setting.
        - Our own networks may all share a blind spot, which such matches cannot show. Games against other engines that play Chess960 could.
        - The strongest test: two networks from equal amounts of data, one with some Chess960 games in it, compared in both games. The training records would first have to say which rook a castling right needs.
        - **First a baseline, before any Chess960 game is trained on** (from the same outside source; David wants it remembered, and does not expect to train on Chess960 soon):

            | Test | What it is for |
            |---|---|
            | kira-15 against kira-17, standard chess | the gain we already know |
            | kira-15 against kira-17, Chess960 | how much of what was learned carries over |
            | Kira's own score against Stockfish's, on Chess960 positions | the evaluation by itself |
            | Calvin's full search against Stockfish's, on Chess960 positions | how well it really plays |

            The last two need the same measure on standard positions beside them, or the numbers say little. Stockfish only judges there (decision 45).
        - A side measure only. Standard chess decides which network is kept.
    - **On Lichess** the bot could accept Chess960 challenges, and CCRL keeps a Chess960 list (FRC) for later measurement.
    - **Other variants** (crazyhouse, three-check, atomic, king of the hill and others) change the rules, so each needs its own rules code and almost certainly its own network trained from its own games. Choose by interest and by which ones Lichess bots play.
20. **A research round on features worth adding** (David, 2026-12-21): survey what else would make Calvin more interesting or useful, such as analysis features, playing styles, handicap levels, teaching aids, or new ideas from published research, and bring a ranked list with costs and how each fits the five principles. Not started.
    - **Candidates noted so far, for that round to weigh:**
      - **A self-generated opening book** (David, 2026-12-21; *not needed now*). A book built by Calvin itself, from its own games or by searching openings deeply ahead of time, never from outside games or books; an outside book would break principle 2. The 2026-12-21 game review found the opening to be Calvin's strongest phase (0.69 blunders per 100 moves, against 2.05 in the middlegame), so a book would gain little for now. Self-generated endgame tablebases are already named as Milton.

## Old open items

Items 3 to 10 of section 14 of the old `PLAN.md`, as they stood on 2026-12-21. `PLAN.md` sections 4 and 6 say what became of each; items 6 and the last line of 9 fell away with the CUDA port (decision 48).

3. **How far trust's precedence reaches** (section 9): the working reading is harness-side only; confirm with David if a case arises that touches the engine or training.
4. **Coverage floors:** revisit once real code exists.
5. **Overflow checks in shipped builds:** measured, and kept (decision 56).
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
   - The fuzz run is our own seeded one, because the usual Rust fuzzer needs a nightly compiler and third-party code. (Since 2026-12-22 the `proptest` crate makes the damage.)
   - The wording of the additional permission for `kira-cuda` (5.3) waits until that crate exists.
10. **Checks from section 7.5 that wait for the code they check:** thread sanitiser (multi-threaded search, build step 6). Mutation testing needs a tool that is not installed yet.

## What 60% against Stockfish means

Section 2.1 of the old `PLAN.md`.

### 2.1 What 60% against Stockfish means

- **60% is about +70 Elo over Stockfish.**
- **The best challenger in the world is about 60 Elo behind.** In the TCEC Season 29 superfinal (2026), Stockfish beat Reckless +41 =36 −23 over 100 games, so the number two engine scored 41%.
- **The target moves.** Stockfish 18 (early 2026) and Stockfish 19 (September 2026) each claimed up to about 45 Elo over their predecessor. Stockfish is tested on a volunteer network with thousands of cores.
- **"Max settings" needs a definition.** From balanced openings at long time controls, top engines draw nearly every game. Proposed yardstick: same machine, same threads and memory, unbalanced openings each played twice with colours swapped, at both a short and a long time control.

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
