# Calvin

**Calvin is written with an AI assistant.** The code in this repository is written by Claude, an AI model made by Anthropic, under the direction of David Moore, who sets the goals and makes the design decisions.

Calvin is given the rules of chess and nothing else. Its evaluation is learned entirely from games it plays against itself, starting from random numbers. No code or data from other chess engines is copied into it, and [`PROVENANCE.md`](PROVENANCE.md) records the paper or description each technique was implemented from.

We do not call this a clean-room implementation. The AI model was trained on public text, which includes open-source chess engines, so that claim could not be verified.

## Where it stands

Calvin knows the rules, looks ahead and manages its clock. **It still plays with a network of random numbers,** so it finds checkmates that are within its reach and otherwise plays without a purpose. The generator of self-play games and the trainer exist and work. Repeating that loop until the network is worth playing with is the next step.

[`PLAN.md`](PLAN.md) has the goals, the design and the order of work.

## Running it

Calvin is a UCI engine: it has no board of its own and runs inside a chess program such as Cute Chess or Arena.

Install Rust from [rustup.rs](https://rustup.rs), then:

```
cargo build --release
```

Add `target/release/calvin` (`calvin.exe` on Windows) to your chess program as a UCI engine.

| Option | Meaning |
|---|---|
| `Hash` | Memory for remembering positions already searched, in megabytes. |
| `Threads` | Always 1 for now. |
| `MultiPV` | How many of the best lines to show. |
| `Move Overhead` | Time to allow for delivering a move, in milliseconds. |
| `EvalFile` | A network to play with instead of the built-in one. |

`calvin bench` searches a fixed set of positions and prints how many it looked at and how fast.

## Teaching it

Calvin learns in rounds. The best network so far plays thousands of games against itself, a new network is trained on them, and the two play a match. The new one is kept only if it wins. This runs three rounds:

```
cargo build --release
cargo run --release -p levy -- rounds=3
```

It needs [fastchess](https://github.com/Disservin/fastchess) on the `PATH`, or named by the `FASTCHESS` variable.

- [`networks/`](networks) has every network that was kept. Calvin plays with any of them through the option `EvalFile`.
- [`results/`](results) has the outcome of every round, including the failures, and how to repeat it.

## Working on it

[`CONTRIBUTING.md`](CONTRIBUTING.md) explains the checks, and [`ARCHITECTURE.md`](ARCHITECTURE.md) how the code is laid out. Departures from the project's Rust standards are listed in [`DEVIATIONS.md`](DEVIATIONS.md), and speed measurements in [`PERFORMANCE.md`](PERFORMANCE.md).

## Licence

Copyright 2026 David Moore. GNU General Public License, version 3 or later: see [`LICENSE`](LICENSE).
