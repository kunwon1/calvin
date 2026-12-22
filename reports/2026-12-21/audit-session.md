# The audit session of 2026-12-21: a full record

The findings of the audit are in [`audit.md`](audit.md). This is the record of the session that produced them: what was asked, what was read and run, everything the reviewers and researchers reported, what David decided and in what words, and what was changed. It is longer than the audit on purpose. Anything in the audit that needs its evidence has it here.

Written by Claude at the end of the session. The repository was read at commit `15c9f96` (Calvin 0.3.0); the session's changes are commit `c7b8ac5` and the one that adds this file, on the branch `audit-2026-12-21`.

## 1. What was asked

David, at the start, in his words:

- "the project is at a point where it's necessary to get an outside point of view, a review, an audit, to see if things are headed in the right direction."
- "Review the project in its entirety. This includes a code review and an implementation review, I want you to look at this as an experienced Rust engineer first, and as a Chess expert second."
- "my goal through this review is to figure out if there's anything on the engineering side we need to fix now before the engine gets more complicated, any practice we need to change, any tool we need to adopt."
- "I want to look at the chess implementations specifically, for the same reason. Make sure we're building on solid ground, make sure we aren't missing anything."
- "both will also look at future plans and audit them in the same way."
- "I want an opinion on the philosophical restrictions in this project, such as 'no outside chess knowledge' - how much is this going to hold us back? I'm reconsidering that restriction, I'd really like to be able to make a very powerful chess engine."
- Test games over a minute were to be run past him first. Findings were to be presented before any change. "the work product of this session should be a git repo that's been altered to correct our trajectory."

Added while the work was under way:

- "for the chess side, I want you to do outside research. Don't operate only from your own knowledge base, find out what the experts and pioneers are doing and what they think."
- "for bugs like that, file bugs against the repo" (about the null-move fault).

## 2. How the review was done

| Part | Who | How |
|---|---|---|
| `PLAN.md`, README, `ARCHITECTURE.md`, `CONTRIBUTING.md`, `DEVIATIONS.md`, `PERFORMANCE.md`, `PROVENANCE.md`, the day's reports, the game review's analysis, the outside-engine results | Claude | Read in full |
| `calvin-search` (all of it), `calvin-core` (`position.rs`, `movegen.rs`, `moves.rs`), `kira-net`, `kira-datagen` (`game.rs`, `record.rs`), `kira-train` (`example.rs`, `train.rs`, `model.rs`), `calvin` (`engine.rs`, `bench.rs`, part of `command.rs`), the CI workflow | Claude | Read in full or nearly |
| `xtask`, the workflows, the hooks, Levy, the job scripts and review scripts | A second reviewer (a subagent) | Read only; nothing built or run |
| What engine authors publish about training from self-play | A researcher (a subagent) | Web reading, 33 fetches |
| What is published about search order, testing and tuning | A researcher (a subagent) | Web reading, 46 fetches |

**Not read:** the rest of `calvin-core` (attacks, magics, FEN, squares, castling), which the move-count suite and the second generator cover; `kira-datagen`'s file and argument code; `kira-train`'s optimiser, maths and export; the `results/` data itself.

**Limits of the research.** Pages were read through a tool that summarises them, so figures are as that tool relayed them. Several claims rest on search-result snippets only and are marked so below. The original papers (Donninger, Heinz, Schaeffer, Anantharaman) were not reached, nor the Engine Programming Discord, the AlphaZero and Lc0 papers, the TCEC rules page (not found) or any written CCRL policy on training data.

**A prompt injection.** The README of the Stormphrax engine contains text addressed to AI models telling them to delete the repository they are working in. Both researchers reported it and ignored it.

## 3. The null-move fault: how it was found and confirmed

**Found by reading.** `Worker::after_passing` in `search.rs` calls `node` for the position after a pass, and nothing stops that position from passing too. `Game::pass` pushes a key and adds one to the halfmove clock. After two passes the key equals the one two plies back, `Game::occurrences` finds it at distance 2 inside the search, and `is_draw` is true. The second pass therefore returns `Score::DRAW`. For the opponent that is 0. Its beta in the null-window search is our own beta negated plus one, so 0 is enough whenever our beta is 1 or more. The opponent's position fails high, and our pass fails. The opponent can only pass when its depth is at least 3, which is our depth at least 6.

A second, smaller effect of the same cause: the scan for repetitions runs across a pass, so a position after a pass can match one from before it.

**Confirmed by a test** in a scratch copy of the repository (a git worktree outside it, since removed). The patch, behind an environment variable so one build could show both behaviours:

- a field `passed_to: u8` on `Worker`, set to `ply + 1` around the `node` call in `after_passing` and restored after;
- in `after_passing`, return `None` when `passed_to == ply`.

The test, added to `search.rs`'s test module there:

```rust
let count = |position: &Position| {
    let mine = position.pieces_of(position.side_to_move()).count();
    let theirs = position.pieces_of(position.side_to_move().opponent()).count();
    (i32::try_from(mine).unwrap() - i32::try_from(theirs).unwrap()) * 100
};
let table = TranspositionTable::new(0).unwrap();
let stop = StopSignal::default();
let search = Search::new(&count, &table, &stop);
let limits = Limits::default();
// White is three pieces up; both sides have pieces; nothing hangs.
let text = "1n2k3/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQ - 0 1";
for depth in [4u8, 5, 6, 7] {
    for beta in [-100, 0, 1, 100, 200] {
        let game = Game::new(text.parse().unwrap());
        let mut worker = Worker::new(&search, &limits, &game);
        let answer = worker.after_passing(depth, 1, Score::evaluation(beta));
        // print depth, beta, answer and worker.nodes
    }
}
```

Result, answer and positions looked at:

| Depth | Beta | As released | Two passes in a row forbidden |
|---|---|---|---|
| 4 | any of the five | 600, 21 | 600, 21 |
| 5 | any of the five | 600, 41 | 600, 41 |
| 6 | −100, 0 | 600, 101 | 600, 100 |
| 6 | 1, 100, 200 | **none, 2** | 600, 100 |
| 7 | −100, 0 | 600, 374 | 600, 373 |
| 7 | 1, 100, 200 | **none, 2** | 600, 373 |

This is the regression test step A1 asks for: at depth 6 and 7 with beta above zero, `after_passing` must return a score.

**Effect on the search, roughly.** The same build, `go depth 11` with kira-15, one run each, on a desktop that was doing other work:

| Position | As released | Patched |
|---|---|---|
| `r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1` | not finished in 60 s (over 72 million positions at the speed measured) | 38,297,615 in 31.9 s, score −85 |
| `r1bq1rk1/pp2bppp/2n1pn2/3p4/2PP4/2N1PN2/PP2BPPP/R1BQ1RK1 w - - 0 9` | 6,702,063 in 5.3 s, score +85 | 9,078,883 in 7.4 s, score +88 |
| `2r3k1/5ppp/p3p3/1p1nP3/3N4/1P3P2/P5PP/2R3K1 w - - 0 25` | 12,213,175 in 10.0 s, score −22 | 10,314,127 in 8.5 s, score −22 |

A fourth position was in the script and its output was cut off. Three positions say little: the gain in strength is unknown and needs a timed match. No games were played in the session.

**Why `bench` missed it:** `bench` searches to depth 5, and the fault starts at 6.

## 4. Everything found in the engine

Findings from reading, unless marked as measured. Those in **bold** became issues.

**Search (`search.rs`)**

- **The null-move fault above** (issue 1).
- The null move has a fixed reduction (the reply is searched at depth minus 3), no condition on the evaluation, and is not stored in the table.
- The root searches every move with the window from the best score so far to infinity: a full window, not a null window. Principal variation search starts one ply down.
- There are no aspiration windows. The journal records them rejected at −9 ± 14 together with principal variation search at the root, at 10,000 positions a move. That interval includes zero and small gains, and the two were never tested apart.
- The evaluation is never used inside the main search, only at the leaves. So there is no reverse futility pruning, futility pruning, razoring or "improving".
- Late move reductions are 1 ply, or 2 from depth 6 and the ninth move on, starting at the fourth move at depth 3 or more.
- History is only ever increased, by depth squared on a cut-off, and halved all round when one entry passes about a million. Quiet moves tried before the one that cut off are not lowered. There is no continuation history and no capture history.
- Captures and promotions are tried in the order the generator made them.
- The exchange search (`settle`): any capture first, then only captures on the square where the last move landed. It does not use the table. It calls `legal_moves()` at every position and evaluates before checking whether it is in check.
- `gives_check` plays a move and takes it back, and then `try_move` plays it again.
- `ordered` builds two heap-allocated lists at every position.
- `Worker::play` updates the network's views for every move tried, before it is known whether the position is evaluated.
- Table cut-offs are taken in the main line too, and without regard to the fifty-move count. Common at this level; listed as step C15.
- The check extension, the mate-score handling in the table and the unfinished-depth rule all read as correct.

**Table (`table.rs`):** one entry to a slot, 16 bytes, the whole key checked, replaced unless the entry is deeper and from the same search. Sound. The lock-free scheme is right.

**Game history (`game.rs`):** `is_draw` and `memory_key` each walk back through the keys, so twice per position. `is_drawn_by_fifty_moves` may generate every legal move.

**Rules (`calvin-core`):** nothing wrong found in making and unmaking moves, en passant kept only when legal, castling, keys, pins and checks, dead positions.

**Front end (`calvin`)**

- **`score cp` prints the search's own unit** (issue 4): `LOGIT` is 255 for one step of the network's output. The game review's "Calvin's median +175 against Stockfish's +448" is partly this.
- **`bench` is 16 positions to depth 5**, about half a million positions (issue 2).
- No `hashfull` or `seldepth` in the output; not needed.

**Network (`kira-net`):** 768 inputs, 64 hidden numbers for each of two views, one output, a plain cut-off at 0 and 255, integer arithmetic with limits that make overflow impossible. Sound. The size is a compile-time constant.

**Generator (`kira-datagen`):** 8 or 9 random opening plies; a fixed number of positions a move (Levy's default is 2,000); positions kept when not in check, the best move quiet and no mate in sight; games run to the end or 600 plies with no adjudication; 32-byte records. In line with published practice. Openings that the random moves leave badly unbalanced are not filtered out.

**Trainer (`kira-train`)**

- Cross-entropy loss on the sigmoid of the output, Adam, 20 epochs, batches of 4,096, the learning rate falling from 0.002 to a twentieth of that, the best epoch on held-out positions kept. Each round trains from random weights on a window of 4 rounds.
- The target is half search score and half result, and the result is `0.5 ± 0.5 × 0.998^(plies still to go)`. A win 80 plies off is taught as 0.93, 120 as 0.89, 200 as 0.84.
- Each batch is split into a fixed 6 parts, one thread each, so that the sums come out the same everywhere. On a 32-processor server the trainer still uses 6.
- About 115 positions come from each game (688,058 from 6,000), so a round of 64,000 games is about 7 million and a window of 4 about 30 million.

## 5. Everything the tooling review reported

The second reviewer's report, in full substance. Claude checked two of its points; where that changed anything it says so. The rest is as reported, read from the files and not run.

**Cloud billing**

- Two safeguards have never been seen working: the timer at the deadline and deletion by the GitHub workflow, after about fifteen servers. The plan asked for that proof before the first large server.
- `results/outside-yardstick-2026-12-21-files/jobs/run-example.sh` line 7 runs `echo yes | cargo xtask cloud up c3-64 5`, which defeats the question, and has no `set -e`, so a failed `up` falls through to `cloud run`.
- `up` needs only one watchdog to have passed, not both (`xtask/src/cloud/up.rs`, about lines 272 to 281). The watchdog on David's computer is outside the repository.
- `github_fault` takes the newest finished run of any kind (`up.rs` about line 199), so a run started by hand makes a dead schedule look alive; that case only warns.
- A server whose job never starts idles to its deadline: if `cloud run` fails in `settle`, in the copy or in the `job.sh` check (`cloud/job.rs` about lines 194 to 206), nothing deletes it early. `collect` returns before `down` when results cannot be reached (about line 307).
- One unreadable line in the server list aborts the whole `reap` before any deletion (`cloud.rs` about lines 205 to 221 and 295). It fails loudly.
- Servers in the state `DELETING` are skipped for good (`cloud.rs` about line 188); `reap` passes while one is stuck.
- The reaper workflow builds the engine every 30 minutes, because `xtask` depends on `calvin` and the workflow has no cache. A broken `main` stops this watchdog.
- The reaper on the server needs GitHub at start-up to download `ovhcloud` (`cloud/reaper.sh` lines 23 to 36), and retries for ever otherwise.

**Secrets and personal data**

- A scan found no email addresses, no employer name and no real addresses; commits use the no-reply address. `51.81.1.2` in a test in `job.rs` looks like a made-up value (not verified).
- Errors from `shell::output` print every argument, so a failed `curl` or `ssh` would print a one-file link or a server's address to the terminal. The storage code swallows its `curl` errors today.
- The server's key travels in `--user-data` on the command line and can be read by any process on the server through the metadata service. Job scripts run other people's engines there. The key can only list and delete servers.
- A failed `reap` prints the OVH project's identifier in the workflow's log.
- `curl https://sh.rustup.rs | sh` in the job scripts is not pinned, unlike every other download.

**Checks that can pass without checking**

- **The fuzz run seeds its generator with 1 every time** (issue 3). It damages only 4 positions and 9 commands, with no feedback from coverage. Claude confirmed the seed in `xtask/src/fuzz.rs`.
- The Miri job picks tests by name and by `--skip`; a rename could leave it running none and still green.
- The release workflow's fingerprint check passes when the tagged commit has no `Bench:` line, and its checkout is shallow.
- Releases do not wait for CI. No CI job has a time limit.
- The self-play job plays 20 games at 8 s + 0.08 on a hosted runner, so a game lost on time by chance is possible; `HEAD^1` fails on a first commit.
- The deviation check misses `#[cfg_attr(.., allow(..))]`.

**What the old plan promised against what exists**

| Promised | State |
|---|---|
| Format, Clippy, documentation, licences, deviations, `cargo-deny` | There |
| Coverage floor and ratchet | There |
| Move counts, vector check, `bench` fingerprint | There; the vector check covers AVX2 only |
| Tests on Windows and macOS | There |
| Miri | There, chosen by name |
| Oldest supported Rust | Build only, at 1.100.0 against a pinned 1.100.1 |
| Builds for each processor level | Built, never run |
| Games against the previous build | There; faults only |
| No `unsafe` in the engine's dependencies | True by construction |
| Fuzzing, short and long | There, but the same inputs each time |
| Thread sanitiser | Not there (nothing to check yet) |
| Mutation testing | Not there |
| Signed release files | Not there; checksums only |
| Branch protection | Cannot be seen from the repository |

**Levy and the matches**

- The command Levy builds (`crates/levy/src/contest.rs` lines 52 to 74): two engines that are the same program with different `EvalFile`; `-openings file=8moves_v3.pgn format=pgn order=random -srand <round>`; `-each nodes=10000`; `-rounds <half the cap> -games 2 -repeat`; `-concurrency <processors − 1>`; `-sprt elo0=0 elo1=10 alpha=0.05 beta=0.05 model=logistic`.
- Not set: a time control, Hash or Threads (the engine's defaults apply), adjudication of draws or resignations, recovery after a crash.
- **Levy can only compare networks** (issue 8): `Contest` has one `engine` for both sides. The search-step matches were run by hand, with no script in the repository, while the Lichess bot was running.
- A fixed number of positions cannot see a network that is slower.
- The timed matches on servers ran 30 games at once on 32 virtual processors. If those are two to a core, the clocks are noisy (not verified).
- A network is kept only when the runner says H1 was accepted; H0 and the cap on games (4,000 by default) both discard. The decision is read by matching fastchess's sentences, so a change of wording would read as undecided.
- Training: from random weights each round, seed equal to the round number, a window of 4 rounds that includes rejected rounds' games, the last 5% of the newest data held out.
- **A correction.** The reviewer reported that the loss shown is the lowest over the epochs while the network exported is the last epoch's. Claude read `train` in `kira-train/src/train.rs`: it returns the network from the best epoch. Not a fault.
- Result files record the runner's version, the openings, the seed and the command. The "tree of the crates" recorded comes from git's index, which leaves out untracked files, `Cargo.toml`, `Cargo.lock` and the toolchain. Nothing ties the program used to that tree; its `bench` number would.
- A round's number comes from the highest result file, which is written after a network is promoted, so a crash between the two could repeat a number.

**Size and upkeep**

- `xtask` is 4,718 lines, about 2,950 of them the cloud tooling. The four engine crates are about 6,950.
- "No shell scripts" is broken three ways, none registered: `reaper.sh` and `status.sh` (defensible, since they run before Rust exists on the server), six job scripts of about 830 lines that are mostly copies of each other, and seven Python scripts of 724 lines for the game review.
- JSON is read by searching text (`up.rs` about line 129, `job.rs` about line 90).
- `xtask`'s tests need `sh` on the `PATH` on Windows.

**Worth keeping:** workflows pinned by commit and downloads checked by fingerprint; read-only workflow permissions; the `Ovh` trait with a fake behind it and the tests of every refusal; the price ceiling, one server at a time, the deadline in the server's name and the 12-hour cap; restricted keys and one-file links; the start-up script kept out of messages; Levy's check that a network loads, its scan of games for faults, its endings analysis and the context in every result; hooks and CI calling the same tasks.

## 6. What the researchers found

"Source" means a page that was opened. "Snippet" means a search result only. Inferences are marked.

### 6.1 Training from self-play

**Engines and their data**

| Engine | What its own page says | Standing given |
|---|---|---|
| Stormphrax | "NNUE evaluation trained from zero knowledge starting with random weights"; never uses third-party data; trained with `bullet`, earlier Marlinflow | CCRL Blitz 3368 at version 1.0.0, 3747 at 8.0.0 (8th) |
| Viridithas | Own data, not from zero: began with a hand-written evaluation; some networks include Lichess positions scored again by itself | |
| PlentyChess | "15+ billion self-generated chess positions", `bullet`; does not say whether it began from random weights | CCRL 3642 |
| Carp | (768→1024)×2→1, "fully relies on its own self-play data" | CCRL Blitz 3538 |
| Alexandria, Obsidian | Train on Lc0's data | |
| Reckless, Monty | Origin of data not stated | Reckless 0.9.0: CCRL Blitz 3767 |

Sources: each engine's README on GitHub.

**Authors on starting from random weights** (TalkChess, https://www.talkchess.com/viewtopic.php?p=976198 and p=971105): one engine's first 5 to 10 rounds took hours each and the next 10 took days to weeks; another reached the strength of its hand-written evaluation after 7 or 8 rounds with a 768×32 network and about 100 million positions; a third found 8 hidden numbers already matched its hand-written evaluation; and games by a random network were mostly draws, yet the network trained on them beat the random one every time, as Calvin's did.

**Generating data**

- Positions a move: "5k nodes", "fixed nodes, 5-10k", "6000 soft node" (https://www.talkchess.com/viewtopic.php?p=965863). Stockfish's own sets include 5,000-node sets (https://github.com/official-stockfish/nnue-pytorch/wiki/Training-datasets).
- Openings: 7 to 8 random moves, 10 random plies, 10 to 12 random moves; Viridithas uses no book.
- Adjudication: at a score of 2000, or on a large score held for several moves.
- Filtering: not in check, best move not a capture. `bullet`'s example keeps ply 16 or later, not in check, score within 10,000, quiet moves (https://github.com/jw1912/bullet/blob/main/examples/simple.rs).

**How much data**

- One author "failed with only 15M positions" and recommends "100M+".
- Another: "a few million" for tiny networks; "one billion" is about enough for 256 hidden numbers.
- Another: "at least a couple billion", more for larger networks.
- Zevra's 768×256 network was 44 Elo below its hand-written evaluation on 140 million positions and 126 above on a billion (snippet, https://talkchess.com/viewtopic.php?p=977653).
- Viridithas went from 384 to 512 hidden numbers and lost 31.8 Elo, and concluded the data was too little (https://raw.githubusercontent.com/cosmobobak/viridithas/master/notes/networkhistory.txt).
- *Inference:* Calvin's "128 and 256 gain nothing" is what a few million positions would show. It is roughly a hundred times below where those sizes pay.

**Targets and architecture**

- `bullet`'s simple example: (768→128)×2→1, a squared cut-off (SCReLU), scale 400, quantisation 255 and 64, result weighted 0.75, squared error on the sigmoid, AdamW, learning rate 0.001 cut tenfold every 18 superbatches, 40 superbatches of 6,104 batches of 16,384 (about 100 million positions each).
- `bullet`'s guide: start at 768 inputs and widen the hidden layer "up to at least 1024" before adding layers (https://github.com/jw1912/bullet/blob/main/docs/1-basics.md).
- The weight on the result varies widely between authors: 0.1, 0.3 to 0.5, 1.0.
- Gains reported by single developers:

| Step | Gain | Source |
|---|---|---|
| Squared cut-off | +35.8 ± 11.6 | Viridithas |
| 512 hidden numbers | +19.1 | Viridithas |
| 1,024 hidden numbers | +20.2 | Viridithas |
| Scoring old data again with the new network | +50, then +25 | Viridithas |
| Mirroring left to right | +20, at 10% lower speed | Leorik, https://www.talkchess.com/viewtopic.php?p=987228 |
| Output buckets | about +10 to +14 | Leorik (snippet) |
| King buckets | +80 | snippet only, unverified |

- The Chess Programming Wiki says mirroring makes data "between one and two times more effective", and gives 8 output buckets by piece count (https://www.chessprogramming.org/NNUE).

**Keeping or windowing data:** Viridithas keeps old data and adds new, dropping only runs made with a fault, and scored old data again several times for gains. No source was found that recommends training NNUE on a recent window only; windows are the AlphaZero and Lc0 way (the researcher's recollection, not checked).

**Originality**

- TCEC's 2020 guideline: "All NNUE training data should be generated by the unique engine's own search and/or eval code"; reported dropped in October 2021 (secondhand, https://talkchess.com/viewtopic.php?p=909723).
- In that thread one tester says list testers are "not interested" unless a network is trained on the engine's own games; another says Lc0's data is generally accepted but TCEC and CCC prefer own data, and urges openness.
- No written CCRL policy was found.

**Size and strength:** no controlled ladder of sizes against rating was found. *Inference:* networks with one hidden layer carry engines well past 3400 given a billion positions and a mature search; at 2500 Calvin's limits are data and search, not 64 hidden numbers.

### 6.2 Search, testing and tuning

**Order of features.** The Chess Programming Wiki's "Search Progression" (https://www.chessprogramming.org/Search_Progression) gives: iterative deepening, basic move ordering, quiescence search, transposition table, principal variation search, reverse futility pruning, null-move pruning, late move reductions, butterfly history, killers, late move pruning, futility pruning, internal iterative reductions, improving, pruning by exchange evaluation in quiescence and then in the main search, continuation history, capture history, history pruning, singular extensions, multicut, double and negative extensions, cut-node reductions, correction history, futility in quiescence. An earlier version of the list puts aspiration windows among the fundamentals and calls the logarithmic reduction formula the most principled. Time management with a hard and a soft bound comes straight after iterative deepening. The page gives no Elo figures and advises adjusting numbers after each addition.

**Elo figures are anecdotes:** Leorik's log (https://www.talkchess.com/viewtopic.php?p=922230), in self-play: null move 160, futility about 50, history about 10, reductions with history over 100. A digest of Stockfish lore (https://rentry.co/sf_wisdom): main history about 11, continuation histories about 63, fail-soft about 30. Snippets only: reverse futility about 15, late move pruning 39.

**Testing**

- The Wiki's "Engine Testing" says only changes that affect speed "can be tested with given fixed nodes, fixed time or fixed depth"; otherwise time management should be left to the engine, and search changes "tend to be more sensitive to the time control". *Inference:* gating search steps at fixed positions is not standard; a first look at most.
- Time controls: fishtest 10+0.1 and 60+0.6; the common hobby standard 8+0.08, one thread, Hash 16 (https://dannyhammer.github.io/engine-testing-guide/sprt.html).
- Bounds: the testing guide gives [0, 10] below 2500 or for large features and [0, 5] for stronger engines, [−10, 0] or [−5, 0] for changes that should not lose, alpha and beta 0.05. Stockfish uses [0, 2] and [0.5, 2.5].
- Game pairs (the pentanomial count) save a substantial number of games (fishtest's mathematics page).
- Openings: balanced `8moves_v3` suits weaker engines; unbalanced sets such as UHO are for strong ones, to cut draws.
- Adjudication: the guide's example resigns at 400 for three moves; OpenBench says to adjudicate hard only if it is checked.
- Processors: one or two fewer games than cores if the machine is busy.
- Self-play against rating lists: no authoritative figure; opinion is that self-play overstates.

**Without piece values**

- History with a bounded update and a penalty: `h += clamp(bonus) − h × |bonus| / MAX`, and on a quiet cut-off every quiet move tried before gets the bonus negated (https://www.chessprogramming.org/History_Heuristic).
- Capture history is indexed by the moving piece, the square and the kind of piece taken. Stockfish scores captures by capture history plus a term for the victim's value, and splits good from bad by exchange evaluation.
- No engine was found that orders captures by capture history alone; each one checked keeps a victim-value term.
- Exchange values are tuned in practice: Stormphrax exposes pawn 97, knight 434, bishop 464, rook 646, queen 1289 as tunable numbers. *Inference:* values tuned on an engine's own results are arguably not hand-written knowledge. This is the basis of decision 47.

**Tuning:** OpenBench's SPSA settings (alpha 0.602, gamma 0.101, 8 pairs a point, "hundreds of thousands of games"); weather-factory does the same locally through fastchess.

**Several threads:** shared table, every thread from the root (https://www.chessprogramming.org/Lazy_SMP). Texel measured +72, +76, +73 and +66 Elo for each doubling from 1 to 16 threads at 24 s + 0.24 with 128 MB, and about 39 to 49 with 1 MB (https://talkchess.com/viewtopic.php?p=729012). Stockfish: 8 threads against 1 is +327 at short and +179 at long time controls.

**Time management:** a soft bound checked each depth and a hard one checked every so many positions; `base/20 + inc/2` is called "very competitive" (the Wiki). Stockfish scales its target by a falling score, best-move stability and the share of effort on the best move.

**Repetition and the fifty-move rule:** Stockfish takes no table cut-offs in the main line, none when the fifty-move count is 96 or more (commented as a partial workaround), and returns a draw early when a repetition is one move away and the mover is below a draw. Putting the fifty-move count into the key was not confirmed anywhere and should not be assumed standard.

**About decision 50.** To answer these questions the researchers opened three Stockfish source files and one of Stormphrax's. That was reading for a review. The rule against reading other engines' source to write a feature stands, and whoever implements steps B and C works from the prose sources.

## 7. What David decided, in his words

After the findings were presented:

- "I accept all of your recommendations on restrictions. We will keep the rule against reading other engines' source."
- He asked what Syzygy is. Answer given: the standard endgame tablebases, exact results for every position of up to seven pieces, computed backwards from checkmate; facts like the move counts, allowed by every list, worth a few Elo. Left undecided (decision 51).
- "i want you to file a bug to use third-party where appropriate in tooling, the bug will be closed when the agent has gotten rid of all the re-invented wheels" (issue 5).
- "file a bug to can the cloud tooling and move to openbench" (issue 6). The audit had proposed only freezing the tooling; this went further, and decision 55 records it.
- "file a bug about the hot path that requires using a profiler" (issue 7).
- "file a bug about the search changes being untested" (issue 8).
- "adjust the plan as necessary to adopt your chess recommendations."
- "Except for the exceptions I've already stated, I like ever bit of advice you gave me, and I want it incorporated at every level of planning. I want to be able to hand this repository back to another agent and have a plan that will result in compliance with all of your recommendations."
- "make sure this plan incorporates fixing the open issues. I was thinking about tackling all of them first, but I want to make sure they're fixed correctly, and I realize some of them may depend on foundational work to close correctly."
- "this review session should be summarized in a document in the repo - anything relevant needs to be included" (this file).

Decisions 52 to 54 (timed matches through Levy, the order of work, shell scripts for server jobs) were Claude's proposals, covered by the sixth point above.

## 8. What was changed

**In the repository**, branch `audit-2026-12-21`:

- `PLAN.md` rewritten as the order of work: steps A to G, a "done when" for each item, the open issues in the order to close them, how to work through it, what is parked, and the questions left for David.
- The old plan's other sections moved to `docs/` with their numbers kept: `standards.md` (old sections 4 to 11, revised for the new decisions), `operations.md` (section 12 and items 13, 14, 16, 21, 22), `decisions.md` (section 13, plus decisions 47 to 55), `journal.md` (section 2.4, plus an entry for the audit), `background.md` (Appendix A, the sources, and items 3 to 12 and 17 to 20).
- `reports/2026-12-21/audit.md` and this file.
- README, `CONTRIBUTING.md`, `ARCHITECTURE.md`, `DEVIATIONS.md`, `PROVENANCE.md`, a comment in `Cargo.toml`, comments in two workflows and two strings in `xtask` updated to point at the new files. The README and `ARCHITECTURE.md` no longer say each search step was proven by a match.
- No engine code changed. `cargo xtask ci` passed before the first commit.

**On GitHub:** issues 1 to 8, and a comment on issues 1 and 4 to 8 giving what each depends on.

**Not done, on purpose:** the null-move fix itself, which needs a regression test in the tree and a timed match; any match at all; any push or merge.

## 9. What rests on judgement, not measurement

So that nobody takes these for facts:

- That the narrow exchange search causes the middlegame blunders. Step B6 tests it.
- That the null-move fault is part of why advantages are not converted. The review after step A tests it.
- That the fade flattens the middlegame scale. Step D5 tests it.
- That the hot-path items in issue 7 are where the time goes. Issue 7 requires a profile first.
- That the per-round gate rejects networks that are slightly better. Step D6 changes the gate; the failed rounds were not re-examined.
- That 3400 to 3600 is reachable on this hardware. A reading of what similar engines have done.
- Every figure in section 6 that came from a snippet.
- The two workflow weaknesses in section 5 (Miri by name, the release fingerprint) were read, not reproduced.

## 10. Advice that was given and where it went

Every recommendation made in the session, and the place in the plan that carries it.

| Advice | Where |
|---|---|
| Fix the null move; never pass twice; no repetition across a pass | A1, issue 1 |
| A deeper `bench` | A2, issue 2 |
| Levy plays build against build on the clock; no match by hand | A3, issue 8, decision 52, `standards.md` section 8 |
| `score cp` in centipawns, fitted from own games; redo the review's tables | A4, issue 4 |
| The clock without increment | A5 |
| Test each 0.3.0 search step alone, and the two rejections | A6, issue 8 |
| Profile before changing the hot path | A7, issue 7 |
| Fuzz seed, Miri by name, release gate, time limits, `cfg_attr`, overflow-check cost | A8, issue 3 |
| Standard crates in tooling | A9, issue 5, decision 49 |
| Run the game review again on the fixed engine as a base | End of step A |
| Learned piece values; exchange evaluation; ordered captures; capture history; a whole exchange search; the table in it | B1 to B5, decision 47 |
| Check whether that cured the blunders | B6 |
| The evaluation in the search; reverse futility; refined null move; reductions by formula; history that punishes; aspiration and root search; pruning; reductions without a remembered move; improving; continuation history; singular extensions | C1 to C13 |
| Tune every number by SPSA | C6 |
| Time management that listens to the search; measure `GROWTH` again | C14 |
| Repetition and the fifty-move rule in the table, if still needed | C15 |
| Remove what no longer pays | C16 |
| A trainer that uses all processors and reads from disk | D1 |
| Keep all data; 100 million positions and more | D2, D3, decision 53 |
| The two lineages, on the fixed search | D4 |
| Test the fade and the share of search score | D5 |
| A gate that asks only "not worse" | D6 |
| Score old positions again | D7 |
| Measure what each network has learned | D8, `operations.md` item 22 |
| Width again on enough data; squared cut-off; output buckets; mirroring; king buckets | E1 to E5 |
| Evaluate lazily; keep the vector check | E6 |
| A framework when our trainer is the limit; no CUDA port | E7, decision 48 |
| OpenBench; cloud tooling cut to renting and deleting; prove the two safeguards | F1, issue 6, decision 55 |
| Several threads | F2 |
| Unbalanced openings when draws rise | F3 |
| Mutation testing; signed releases | F4 |
| Rating lists | F5 |
| Syzygy left to David; Milton parked | F6, decision 51 |
| Park variants, the home-built coordinator, the features round, the self-hosted runner | `PLAN.md` section 5 |
| Split `PLAN.md` | Done |
| Server jobs from one template | Decision 54; superseded in practice by issue 6 |
| Keep zero-knowledge evaluation | Principle 1, unchanged |
| Keep the rule against reading other engines' source | Decision 50 (David's) |
