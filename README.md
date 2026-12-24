# Calvin

[![CI](https://github.com/kunwon1/calvin/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/kunwon1/calvin/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/kunwon1/calvin)](https://github.com/kunwon1/calvin/releases)
[![Licence: GPL-3.0-or-later](https://img.shields.io/badge/licence-GPL--3.0--or--later-blue)](LICENSE)
[![Blitz rating on Lichess](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Flichess.org%2Fapi%2Fuser%2Fcalvinbot9000&query=%24.perfs.blitz.rating&label=lichess%20blitz&color=blue)](https://lichess.org/@/calvinbot9000)

**Calvin is written with an AI assistant.** The code in this repository is written by Claude, an AI model made by Anthropic, under the direction of David Moore, who sets the goals and makes the design decisions.

Calvin is given the rules of chess and nothing else. Its evaluation is learned entirely from games it plays against itself, starting from random numbers. No code or data from other chess engines is copied into it, and [`PROVENANCE.md`](PROVENANCE.md) records the paper or description each technique was implemented from.

We do not call this a clean-room implementation. The AI model was trained on public text, which includes open-source chess engines, so that claim could not be verified.

## Where it stands

Calvin knows the rules, looks ahead and manages its clock. Its evaluation is a small network that learned from its own games over many rounds, starting from random numbers; the current one learned from 107 million positions. Its search has the first of the standard techniques that strong engines use to look deeper in the same time, each kept only after it gained in a match on the clock. **It is still early.** It is not on any rating list yet.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/strength-dark.svg">
  <img src="docs/strength-light.svg" alt="Estimated Elo of each release, rising from 1760 for 0.1.0">
</picture>

Each release was measured in matches against engines by other authors, on the scale of the CCRL Blitz list, give or take 35 to 45 Elo. For 0.1.0, its network was measured with the search of 0.2.0.

What has been measured:

- **Against other engines:** 700 games of version 0.5.0 against four versions of Lynx and three of Blunder, at 2 minutes plus 1 second, put it at about **2950 ± 45** on the scale of the CCRL Blitz list. The same opponents put 0.4.0 at about 2750 ± 35. Calvin has outgrown them: the strongest two are rated about 2650, so the next measurement needs stronger ones. This is our own estimate, from games on rented servers, not a CCRL rating.
- **Version 0.5.1** added Chess960 and plays normal chess exactly as 0.5.0 does, so the figures of 0.5.0 stand for it. Its strength at Chess960 has not been measured.
- **Against its own earlier version:** 0.5.0 beat 0.4.0 by 177 ± 37 Elo over 300 games at 30 seconds plus 0.3 a move, with the same search and a new network.
- **Its weaknesses**, from a review of those games with Stockfish: it makes half as many blunders as 0.4.0, but the middlegame is still where it makes them most often. Nearly all come from misjudging a position, not from missing a capture or a short combination. It also underrates a large advantage while the queens are on the board.

Every match and review is in [`results/`](results).

[`PLAN.md`](PLAN.md) has the goals and the order of work, and [`docs/`](docs) the rules, the decisions and the journal. An outside review of the whole project on 2026-12-21 is in [`reports/2026-12-21/audit.md`](reports/2026-12-21/audit.md); it found faults, now listed as [issues](https://github.com/kunwon1/calvin/issues), and changed the order of work.

## Releases

Ready-built programs for Windows and Linux are on the [releases page](https://github.com/kunwon1/calvin/releases), each with its network built in and notes on what changed and what was measured. Versions follow [semantic versioning](https://semver.org): until 1.0, a new minor version means a new network or other change in strength.

## Play it on Lichess

Calvin plays on Lichess as [calvinbot9000](https://lichess.org/@/calvinbot9000), a bot account that plays the latest release and announces its version when a game starts. Anyone can challenge it to bullet, blitz or rapid, rated or casual, at normal chess or Chess960. Its rating there is one more outside measure of its strength; it is new, so the rating is still settling. Every finished game is published, by version, in [calvin-archives](https://github.com/kunwon1/calvin-archives).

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
| `UCI_Chess960` | Play Chess960, where the back rank is shuffled. |

`calvin bench` searches a fixed set of positions and prints how many it looked at and how fast.

## Teaching it

Calvin learns in rounds. The best network so far plays thousands of games against itself, a new network is trained on those and all earlier ones since round 21, and the two play a match. The new one is kept only if it wins. This runs three rounds:

```
cargo build --release
cargo run --release -p levy -- learn --rounds 3 --games 64000
```

It needs [fastchess](https://github.com/Disservin/fastchess) on the `PATH`, or named by the `FASTCHESS` variable. Since round 11, each round plays 64,000 games, which takes a few minutes on a 32-processor rented server and much longer on a desktop; [`CONTRIBUTING.md`](CONTRIBUTING.md) describes the tasks that rent one. Training gives the same network on any machine, so a round can be checked anywhere.

- [`networks/`](networks) has every network that was kept. Calvin plays with any of them through the option `EvalFile`.
- [`results/`](results) has the outcome of every round, including the failures, and how to repeat it.

The training games are too large to keep here, but anyone can make them again, byte for byte. Since round 21 each result names the source code, the network, the seed and the fingerprint of its data:

```
cargo run --release -p kira-datagen -- --network networks/kira-15.kira --seed 21 --games 64000 --nodes 2000 --out round-021.data
git hash-object --no-filters round-021.data
```

## Working on it

[`CONTRIBUTING.md`](CONTRIBUTING.md) explains the checks, and [`ARCHITECTURE.md`](ARCHITECTURE.md) how the code is laid out. Departures from the project's Rust standards are listed in [`DEVIATIONS.md`](DEVIATIONS.md), and speed measurements in [`PERFORMANCE.md`](PERFORMANCE.md).

## Licence

Copyright 2026 David Moore. GNU General Public License, version 3 or later: see [`LICENSE`](LICENSE).
