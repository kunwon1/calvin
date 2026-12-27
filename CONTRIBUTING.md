# Contributing

## Setting up

1. Install Rust from [rustup.rs](https://rustup.rs). The right version is chosen by `rust-toolchain.toml`. On Windows you also need the C++ part of the Visual Studio Build Tools, for its linker.
2. Install [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) and [cargo-deny](https://github.com/EmbarkStudios/cargo-deny), which the push checks use.
3. Switch on the git hooks:

```
cargo xtask install-hooks
```

## Checks

Every check is a `cargo xtask` task. The hooks and CI run the same tasks, so a change that passes here passes there. `cargo xtask` alone lists them.

| When | What runs |
|---|---|
| Before a commit | Format, licence headers, deviation register, lint, tests for the crates you changed |
| Commit message | Its form, and the engine's fingerprint if the commit touches the engine |
| Before a push | `cargo xtask ci`: all of the above, plus every test, documentation, dependencies, coverage, the full move-count suite, the fuzz run, the vector instructions and the fingerprint |

`cargo xtask self-play` plays games under [fastchess](https://github.com/Disservin/fastchess) and fails if any ends in a crash, an illegal move or lost time. Name another build of the engine to play against that instead of itself. It needs fastchess on the `PATH` or named by the `FASTCHESS` variable.

A change to the search or the engine is decided by Levy, playing the new build against the old one on the clock:

```
cargo run --release -p levy -- match --name NAME --new PROGRAM --old PROGRAM --about "what changed"
```

It writes `results/NAME.txt`. Unless told otherwise it plays at 8 s + 0.08 with one thread and Hash 16, and asks whether the new build gains (`elo0=0 elo1=10`); `elo0=-5 elo1=0` asks whether it loses nothing, and `tc=40+0.4` confirms a large change. Run nothing else on the computer meanwhile: look at "lost on time" in the result, which should be zero or close to it. It needs fastchess in the same way.

Two networks are measured against each other in the same engine, at a fixed number of positions a move:

```
cargo run --release -p levy -- networks --name NAME --new NEW.kira --old OLD.kira
```

This plays all its 8,000 games and only estimates the difference, where `match` stops as soon as its test has an answer.

To see where the search spends its time, build it with debug information and take samples of it (Windows; needs Python, nothing else):

```
CARGO_PROFILE_RELEASE_DEBUG=true cargo build --release -p calvin --target-dir target/profile
python results/profile-2026-12-22/sample.py 5 target/profile.txt target/profile/release/calvin.exe bench
```

Do this again when the search changes, and before trying to make anything faster: [`PERFORMANCE.md`](PERFORMANCE.md) has a guess that sounded right and gained nothing, and a cost that nobody had guessed.

`cargo xtask cloud up`, `run`, `fetch`, `status`, `reap` and `down` rent, use and look after servers in the project's OVH account (to be cut back to renting and deleting once OpenBench runs the matches: [issue 6](https://github.com/kunwon1/calvin/issues/6)); no server may exist longer than 12 hours, and `up` asks before spending anything. They need OVH's `ovhcloud` program, logged in, on the `PATH` or named by the `OVHCLOUD` variable.

## Pushing

`main` is protected: it takes only commits that have passed every CI job. Push to a branch first, and when its checks are green, move `main` to the same commit:

```
git push origin HEAD:refs/heads/my-change
git push origin HEAD:main
```

The list of required jobs is kept in the repository's settings on GitHub. When a job in `.github/workflows/ci.yml` is renamed, added or removed, change it there too, or `main` waits for a check that never comes.

## Rules

- **Tests come with the change**, in the same commit. A bug gets a test that fails before it gets a fix.
- **Coverage does not go down.** After raising it, record the new level with `cargo xtask coverage --update`.
- **No `unsafe`, no lint exceptions**, unless there is no alternative and it is registered. See [`DEVIATIONS.md`](DEVIATIONS.md).
- **No code or data from other chess engines.** Name the source of any technique in [`PROVENANCE.md`](PROVENANCE.md).
- **Other engines only as opponents or judges.** They may play Calvin in test matches, and Stockfish may judge Calvin's games after they are played (decisions 42 and 45 in [`docs/decisions.md`](docs/decisions.md)). Their moves and evaluations never go into training data, into the engine, or into tuning. The same holds for Syzygy tablebases, which may only test our own (decision 62).
- **No hand-written chess knowledge** beyond the rules. Piece values the search uses are read out of the network or tuned on Calvin's own games, by code kept here, never typed in (decision 47).
- **No third-party crates in the engine** (`calvin-core`, `calvin-search`, `kira-net`, `calvin`). Tooling may use them (decision 49).
- **A change to how Calvin plays is kept only if a match says so**: run by Levy, on the clock, as [`PLAN.md`](PLAN.md) section 3 describes. Not by hand, and not at a fixed number of positions a move unless only the network changed.

## Commit messages

- The first line starts with a capital letter, has at most 72 characters and no full stop at the end.
- The second line is empty.
- A commit that changes how the engine plays carries a line `Bench: <number>`. The number is the engine's fingerprint: how many positions `calvin bench` looks at. If it is missing or wrong, the hook says what it should be.
- Commits written with an AI assistant carry a `Co-Authored-By` line that says so.
