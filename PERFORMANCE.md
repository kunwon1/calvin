# Performance

Speed measurements, including what the project's safety rules cost. Each entry names the machine, the build and the command, so it can be repeated.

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
