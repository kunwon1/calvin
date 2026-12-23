# Performance

Speed measurements, including what the project's safety rules cost. Each entry names the machine, the build and the command, so it can be repeated.

## 2026-12-23: a trainer that uses the machine

Step D1. Times to train on the real games of the learning rounds, 64 hidden numbers, on six processors:

| | One round (4.6 million positions), 20 epochs | Three rounds (13.8 million), 2 epochs |
|---|---|---|
| Before | 61 s | 17.6 s |
| Now | not timed | 15.3 s |
| Now, built for processors with AVX2 | 31 s | 10.4 s |

- **It learns as well as before:** the loss on positions kept aside ended at 0.47825, where the old one got to 0.47842.
- **The network is the same, bit for bit,** with 1, 4, 6 and 32 threads and with either build. A test holds a number that every system in CI must reach.
- **Where the time of a batch goes,** on one processor with the AVX2 build: 3.1 ms for the gradients, which the processors share, and 0.8 ms for adding the parts up and moving the weights, which they share less well (0.5 ms on six). Bigger batches make the second part matter less.
- **Reading and shuffling** take about 0.11 seconds for a million positions, and go on while the ones before are trained on.
- **On a rented server** (C3-64, 32 processors, AMD EPYC Milan), one time through 10.2 million positions, in whole seconds:

  | Threads | 1 | 8 | 16 | 32 |
  |---|---|---|---|---|
  | Standard build | 15 | 6 | 5 | 6 |
  | AVX2 build | 9 | 5 | 5 | 5 |

  More than 8 threads gain next to nothing. What holds it back was not measured; reading and shuffling is one suspect. All eight runs gave the same network.
- **Shuffling everything together matters.** With 2 million positions at a time out of 13.8 million, the loss after two epochs was 0.48146, not 0.48051. So the trainer takes up to 134 million at a time, which needs 8.6 GB of memory.
- **Machine:** Intel i5-9500, Windows 10, with the Lichess bot running. Single runs. Not yet timed on a server.

## 2026-12-23: the profile of Calvin 0.4.0

The last profile of [issue 7](https://github.com/kunwon1/calvin/issues/7), taken after the search for captures stopped generating every legal move (step B5). `bench` ran at about 3.5 million positions a second. No function takes more than 12% of the time, so there is no single large cost left to remove.

| Function | Own time |
|---|---|
| Playing out captures (`settle`) | 11.8% |
| Ordering moves (`ordered`), without the sorting | 10.6% |
| The main search (`node`) | 8.4% |
| Copying memory, shown as `_intrinsic_setjmpex` | 6.0% |
| Sorting moves, largest part | 5.8% |
| Finding moves of pieces (`piece_moves`) | 5.3% |
| Updating the network's views (`change`) | 5.0% |

- **With everything merged into it,** following the network's views through a move takes 11.8%. A wider network will make that the largest part.
- **Machine:** Intel i5-9500, Windows 10, with the Lichess bot running. 2,584 samples in 12 runs of `bench` (1,415,176 positions), so shares of 1% or less mean little. The whole list is in `results/profile-2026-12-22/0.4.0-bench.txt`.

## 2026-12-23: what overflow checks cost

Calvin at commit `cc03236`, built with overflow checks and without, on a rented OVH C3-64:

| Measure | With | Without | Difference |
|---|---|---|---|
| `bench`, ten runs each, first server | 2.64 million positions a second | 2.71 million | +2.9% |
| `bench`, ten runs each, second server | 3.45 million | 3.49 million | +1.1% |

In a timed match at 8 s + 0.08, the build without them scored -7 ± 12 Elo over 1,551 games, and the test for a gain of 10 failed. So the checks cost little, and any gain from leaving them out is too small to see (`results/server-matches-2026-12-22/`).

## 2026-12-22: the first profile, and what it led to

The search was profiled for the first time ([issue 7](https://github.com/kunwon1/calvin/issues/7)), and the largest costs removed one by one. Calvin looks at **76% more positions a second** and makes exactly the same choices: `bench` counts 4,187,446 positions throughout.

| Change | Commit | Positions a second | Gain |
|---|---|---|---|
| Before | `bf42196` | 1.45 million | |
| A move packed into 16 bits | `19d0d2a` | 1.91 million | +32% |
| Moves ordered without asking for memory | `bd1da8d` | 2.21 million | +17% |
| Lists of moves filled where they are | `c2f0b54` | 2.25 million | +1.3% |
| One look through the moves, not three, when playing out exchanges | `701dae5` | 2.53 million | +12% |
| The network's views kept in a pile | `5d35ec2` | 2.56 million | +1.3% |

A middlegame position searched to depth 13 took 39.3 seconds before and 21.9 after, for the same 49,521,678 positions. (Both were being sampled, which slows them a little.)

**Where the time went**, in parts of the whole (`results/profile-2026-12-22/`, with the middlegame search beside it):

| | Before | After |
|---|---|---|
| Clearing the list of moves, shown as `Position::pieces_of` | 22.7% | gone |
| Finding the legal moves, that clearing included | 43.0% | 36.9% |
| Playing out exchanges, without what it calls | 11.8% | 8.8% |
| Updating the network's views | 5.6% | 9.1% |
| Copying memory, shown as `_intrinsic_setjmpex` | 6.2% | 5.8% |
| Sorting quiet moves | about 2% | 5.7% |
| Finding memory, all `Rtl` functions together | about 6% | gone |

- **In games** at 8 s + 0.08 the faster build beat the one before by +118 ± 26 Elo: 289 won, 113 lost, 138 drawn, none lost on time (`results/hot-path-2026-12-22.txt`).
- **The largest cost was on nobody's list.** A move took four bytes with a gap in it, so the compiler wrote the 323 empty moves of every new list one by one. The profile showed it under a neighbouring line; the machine code showed what it was.
- **One guess gained nothing and was left out:** asking whether a move captures by testing one bit instead of looking up its kind, tried twice (-0.7% and -0.2%).
- **What is left** is mostly finding legal moves. The exchange search still finds all of them at every position to use a few; step B5 of the plan changes that.
- **Machine:** Intel i5-9500, Windows 10, one thread, nothing else heavy running. Each speed is the median of 5 to 7 runs of `calvin bench`, taking turns with the build before it.
- **Build:** Rust 1.100.1, release profile, no CPU-specific options; with debug information for the profiles.
- **Command:** in `CONTRIBUTING.md`. About 1,000 samples a second.

## 2026-12-21: a new `bench`

`calvin bench` now searches 24 positions from our own games to depth 7, where it searched 16 positions from random moves to depth 5. Its numbers cannot be compared with those of older entries. The engine is the same, so this is the baseline for what comes next:

| Version | Positions looked at | Positions a second | Time |
|---|---|---|---|
| 0.3.0's search, kira-15 | 4,499,877 | about 1.37 million | 3.3 s |

- **Machine:** Intel i5-9500, Windows 10, one thread, two runs with the Lichess bot running, so on the slow side.
- **Build:** Rust 1.100.1, release profile, no CPU-specific options.

## 2026-12-21: the search of Calvin 0.3.0

`calvin bench`, one thread, Calvin 0.3.0 (kira-15 built in):

| Version | Positions looked at | Positions a second |
|---|---|---|
| 0.2.0 | 651,154 | about 1.7 million |
| 0.3.0, with five search steps | 495,964 | about 1.32 million |

- The new search looks at fewer positions to reach the same depth, but each one costs a little more. Ordering moves by what ended earlier searches, and checking whether a late move gives check, both add work per position.
- At equal time, 0.3.0 still beat 0.2.0 by +313 ± 50 Elo (`results/search-steps-2026-12-21.txt`).
- **Machine:** Intel i5-9500, Windows 10, one thread, two runs with the Lichess bot playing at the same time, so the speeds are on the slow side.
- **On a rented OVH C3-64,** the same build counted 1.96 to 2.18 million positions a second, and 0.2.0 2.39 to 2.65 million, in single runs at the start of each outside-engine job.
- **Build:** Rust 1.100.1, release profile, no CPU-specific options.

## 2026-12-20: Kira updated move by move, and the trainer

`calvin bench`, one thread, with a hidden layer twice as large as before:

| Version | Positions a second |
|---|---|
| Every position from scratch, 32 hidden numbers (below) | 620,000 |
| Updated move by move, 64 hidden numbers | 850,000 |
| The same, with both updates vectorised | 1,520,000 |
| The same, built for AVX2 processors | 1,680,000 |

- **Generating data:** 6,000 games at 2,000 positions a move gave 688,058 training positions in 422 seconds on six threads.
- **Training:** about 1.2 million positions a second on six threads.
- **Machine and build:** as below. Single runs with other programs running.

## 2026-12-19: search, first version

`calvin bench` looks at 713,388 positions at about 620,000 a second, on one thread. Each evaluation is worked out from scratch; updating it move by move comes in build step 3.

- **Machine:** Intel i5-9500, Windows 10. A single run with other programs running.
- **Build:** Rust 1.100.1, release profile, no CPU-specific options.

## 2026-12-19: move generation, first version

Counting move sequences (perft) with fully safe code, bounds checks and overflow checks on. The last move of each sequence is counted without being played.

| Position | Depth | Sequences | Time | Per second |
|---|---|---|---|---|
| start | 6 | 119,060,324 | 1.87 s | 64 million |
| middlegame | 5 | 193,690,690 | 1.96 s | 99 million |
| discovered | 5 | 89,941,194 | 0.96 s | 94 million |
| quiet | 5 | 164,075,551 | 1.77 s | 93 million |

- **Machine:** Intel i5-9500, Windows 10, one thread. A single run, with a compiler and tests running at the same time, so the times are on the slow side.
- **Build:** Rust 1.100.1, release profile, no CPU-specific options.
- **Command:** `cargo xtask perft`. The positions are in `crates/calvin-core/tests/data/perft.txt`.

There is no `unsafe` version to compare with, so this does not say what safety costs. It is the baseline for that comparison.
