# Calvin

[![CI](https://github.com/kunwon1/calvin/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/kunwon1/calvin/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/kunwon1/calvin)](https://github.com/kunwon1/calvin/releases)
[![Licence: GPL-3.0-or-later](https://img.shields.io/badge/licence-GPL--3.0--or--later-blue)](LICENSE)
[![Blitz rating on Lichess](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Flichess.org%2Fapi%2Fuser%2Fcalvinbot9000&query=%24.perfs.blitz.rating&label=lichess%20blitz&color=blue)](https://lichess.org/@/calvinbot9000)

### ♞ [Play against Calvin now](https://kunwon1.github.io/calvin/#play) · [Watch Calvin play itself](https://kunwon1.github.io/calvin/#watch)

Both run entirely in your browser, with nothing to install.

**Calvin is written with an AI assistant.** The code in this repository is written by Claude, an AI model made by Anthropic, under the direction of David Moore, who sets the goals and makes the design decisions.

Calvin is given the rules of chess and nothing else. Its evaluation is learned entirely from games it plays against itself, starting from random numbers. No code or data from other chess engines is copied into it, and [`PROVENANCE.md`](PROVENANCE.md) records the paper or description each technique was implemented from.

We do not call this a clean-room implementation. The AI model was trained on public text, which includes open-source chess engines, so that claim could not be verified.

## Where it stands

Calvin knows the rules, looks ahead and manages its clock. Its evaluation is a small network that learned from its own games over many rounds, starting from random numbers; the current one learned from 216 million positions. Its search has many of the standard techniques that strong engines use to look deeper in the same time, each kept only after it gained in a match on the clock. **It is still early.** It is not on any rating list yet.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/strength-dark.svg">
  <img src="docs/strength-light.svg" alt="Estimated Elo of each release, rising from 1760 for 0.1.0">
</picture>

Each release was measured in matches against engines by other authors, on the scale of the CCRL Blitz list, give or take 25 to 45 Elo. For 0.1.0, its network was measured with the search of 0.2.0.

What has been measured:

- **Against other engines:** 600 games of version 0.6.0 against versions of Lynx, Zahak and Tcheran, at 2 minutes plus 1 second, put it at about **3235 ± 25** on the scale of the CCRL Blitz list. Weaker opponents put 0.5.0 at about 2950 ± 45. This is our own estimate, from games on rented servers, not a CCRL rating.
- **At Chess960** its strength has not been measured, and it lost all of its first eight games against other bots on Lichess. Something is wrong there that we have not looked into yet.
- **Its weaknesses**, from a review of those games with Stockfish: for each move it makes a third fewer blunders in the middlegame than 0.5.0, but no fewer in the endgame. Nearly all come from misjudging a position, not from missing a capture or a short combination. It also underrates a large advantage while the queens are on the board.

Every match and review is in [`results/`](results).

[`PLAN.md`](PLAN.md) has the goals and the order of work, and [`docs/`](docs) the rules, the decisions and the journal. An outside review of the whole project on 2026-12-21 is in [`reports/2026-12-21/audit.md`](reports/2026-12-21/audit.md); it found faults, now listed as [issues](https://github.com/kunwon1/calvin/issues), and changed the order of work.

## Releases

Ready-built programs for Windows and Linux are on the [releases page](https://github.com/kunwon1/calvin/releases), each with its network built in and notes on what changed and what was measured. Versions follow [semantic versioning](https://semver.org): until 1.0, a new minor version means a new network or other change in strength.

## Play it on Lichess

Calvin plays on Lichess as [calvinbot9000](https://lichess.org/@/calvinbot9000), a bot account that plays the latest release and announces its version when a game starts. Anyone can challenge it to bullet, blitz or rapid, rated or casual, at normal chess. Its rating there is one more outside measure of its strength; it is new, so the rating is still settling. Every finished game is published, by version, in [calvin-archives](https://github.com/kunwon1/calvin-archives).

## In the browser

The [page](https://kunwon1.github.io/calvin/) runs the newest version from `main`, compiled to WebAssembly. It searches exactly as the ordinary program does, but on one thread, at up to three quarters of the speed, and it forgets what it found between moves, so it is somewhat weaker. `cargo xtask web` builds it into `target/web`, from where any web server can offer it.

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

- [`networks/`](networks) has every network that was kept. Calvin plays with a network of its own size through the option `EvalFile`; an older one needs the Calvin of its time.
- [`results/`](results) has the outcome of every round, including the failures, and how to repeat it.

The training games are too large to keep here, but anyone can make them again, byte for byte. Since round 21 each result names the source code, the network, the seed and the fingerprint of its data. The first of the eight sets that kira-19 learned from is made by the source code of that day:

```
git checkout 560b56c
cargo run --release -p kira-datagen -- --network networks/kira-18.kira --seed 25 --games 320000 --nodes 2000 --out 25.data
git hash-object --no-filters 25.data
```

## Working on it

[`CONTRIBUTING.md`](CONTRIBUTING.md) explains the checks, and [`ARCHITECTURE.md`](ARCHITECTURE.md) how the code is laid out. Departures from the project's Rust standards are listed in [`DEVIATIONS.md`](DEVIATIONS.md), and speed measurements in [`PERFORMANCE.md`](PERFORMANCE.md).

## Licence

Copyright 2026 David Moore. GNU General Public License, version 3 or later: see [`LICENSE`](LICENSE).
