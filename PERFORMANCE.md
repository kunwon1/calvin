# Performance

Speed measurements, including what the project's safety rules cost. Each entry names the machine, the build and the command, so it can be repeated.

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
