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

One round of learning is to play games and train on them:

```
cargo run --release -p kira-datagen -- out=round1.data games=6000 seed=1
cargo run --release -p kira-train -- data=round1.data out=round1.kira
```

Then set the option `EvalFile` to `round1.kira`. For the next round, give the generator `network=round1.kira`. The same seeds give the same data on any machine, and the same network on the same machine.

## Working on it

[`CONTRIBUTING.md`](CONTRIBUTING.md) explains the checks, and [`ARCHITECTURE.md`](ARCHITECTURE.md) how the code is laid out. Departures from the project's Rust standards are listed in [`DEVIATIONS.md`](DEVIATIONS.md), and speed measurements in [`PERFORMANCE.md`](PERFORMANCE.md).

## Licence

Copyright 2026 David Moore. GNU General Public License, version 3 or later: see [`LICENSE`](LICENSE).
