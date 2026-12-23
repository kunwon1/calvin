# Calvin

[![CI](https://github.com/kunwon1/calvin/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/kunwon1/calvin/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/kunwon1/calvin)](https://github.com/kunwon1/calvin/releases)
[![Licence: GPL-3.0-or-later](https://img.shields.io/badge/licence-GPL--3.0--or--later-blue)](LICENSE)
[![Blitz rating on Lichess](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Flichess.org%2Fapi%2Fuser%2Fcalvinbot9000&query=%24.perfs.blitz.rating&label=lichess%20blitz&color=blue)](https://lichess.org/@/calvinbot9000)

**Calvin is written with an AI assistant.** The code in this repository is written by Claude, an AI model made by Anthropic, under the direction of David Moore, who sets the goals and makes the design decisions.

Calvin is given the rules of chess and nothing else. Its evaluation is learned entirely from games it plays against itself, starting from random numbers. No code or data from other chess engines is copied into it, and [`PROVENANCE.md`](PROVENANCE.md) records the paper or description each technique was implemented from.

We do not call this a clean-room implementation. The AI model was trained on public text, which includes open-source chess engines, so that claim could not be verified.

## Where it stands

Calvin knows the rules, looks ahead and manages its clock. Its evaluation is a small network that has been through twenty rounds of learning from its own games, starting from random numbers. Its search has the first of the standard techniques that strong engines use to look deeper in the same time. Together they were measured as a large gain; one by one they were tested at a fixed number of positions a move, which is weaker evidence than a match on the clock, and they are being tested again ([issue 8](https://github.com/kunwon1/calvin/issues/8)). **It is still early.** It is not on any rating list yet.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/strength-dark.svg">
  <img src="docs/strength-light.svg" alt="Estimated Elo of each release, rising from 1760 for 0.1.0">
</picture>

Each release was measured in matches against engines by other authors, on the scale of the CCRL Blitz list, give or take 35 to 45 Elo. For 0.1.0, its network was measured with the search of 0.2.0.

What has been measured:

- **Against other engines:** 700 games of version 0.3.0 against four versions of Lynx and three of Blunder, at 2 minutes plus 1 second, put it at about **2500 ± 35** on the scale of the CCRL Blitz list, and 0.2.0 at about 2150 ± 36. This is our own estimate, from games on rented servers, not a CCRL rating.
- **Against its own earlier versions:** the search in 0.3.0 beat 0.2.0 by 313 ± 50 Elo over 208 games at 30 seconds plus 0.3 a move. The network built into 0.2.0 beat the one in 0.1.0 by 197 ± 17 Elo over 2,000 games at 10,000 positions a move. Both gains held up against the other engines.
- **Its weaknesses**, from a review of those games with Stockfish: it gives back advantages in the middlegame, where most of its mistakes are. It also undervalues the opponent's passed pawns.

Every match and review is in [`results/`](results).

[`PLAN.md`](PLAN.md) has the goals and the order of work, and [`docs/`](docs) the rules, the decisions and the journal. An outside review of the whole project on 2026-12-21 is in [`reports/2026-12-21/audit.md`](reports/2026-12-21/audit.md); it found faults, now listed as [issues](https://github.com/kunwon1/calvin/issues), and changed the order of work.

## Releases

Ready-built programs for Windows and Linux are on the [releases page](https://github.com/kunwon1/calvin/releases), each with its network built in and notes on what changed and what was measured. Versions follow [semantic versioning](https://semver.org): until 1.0, a new minor version means a new network or other change in strength.

## Play it on Lichess

Calvin plays on Lichess as [calvinbot9000](https://lichess.org/@/calvinbot9000), a bot account that plays the latest release and announces its version when a game starts. Anyone can challenge it to bullet, blitz or rapid, rated or casual. Its rating there is one more outside measure of its strength; it is new, so the rating is still settling. Every finished game is published, by version, in [calvin-archives](https://github.com/kunwon1/calvin-archives).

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
cargo run --release -p levy -- learn --rounds 3 --games 64000
```

It needs [fastchess](https://github.com/Disservin/fastchess) on the `PATH`, or named by the `FASTCHESS` variable. Since round 11, each round plays 64,000 games, which takes a few minutes on a 32-processor rented server and much longer on a desktop; [`CONTRIBUTING.md`](CONTRIBUTING.md) describes the tasks that rent one. Training gives the same network on any machine, so a round can be checked anywhere.

- [`networks/`](networks) has every network that was kept. Calvin plays with any of them through the option `EvalFile`.
- [`results/`](results) has the outcome of every round, including the failures, and how to repeat it.

## Working on it

[`CONTRIBUTING.md`](CONTRIBUTING.md) explains the checks, and [`ARCHITECTURE.md`](ARCHITECTURE.md) how the code is laid out. Departures from the project's Rust standards are listed in [`DEVIATIONS.md`](DEVIATIONS.md), and speed measurements in [`PERFORMANCE.md`](PERFORMANCE.md).

## Licence

Copyright 2026 David Moore. GNU General Public License, version 3 or later: see [`LICENSE`](LICENSE).
