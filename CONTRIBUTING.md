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
| Commit message | Its form |
| Before a push | `cargo xtask ci`: all of the above, plus every test, documentation, dependencies, coverage, the full move-count suite and the fuzz run |

`cargo xtask self-play` plays games under [fastchess](https://github.com/Disservin/fastchess) and fails if any ends in a crash, an illegal move or lost time. It needs fastchess on the `PATH` or named by the `FASTCHESS` variable.

## Rules

- **Tests come with the change**, in the same commit. A bug gets a test that fails before it gets a fix.
- **Coverage does not go down.** After raising it, record the new level with `cargo xtask coverage --update`.
- **No `unsafe`, no lint exceptions**, unless there is no alternative and it is registered. See [`DEVIATIONS.md`](DEVIATIONS.md).
- **No code or data from other chess engines.** Name the source of any technique in [`PROVENANCE.md`](PROVENANCE.md).
- **No hand-written chess knowledge** beyond the rules, not even piece values.

## Commit messages

- The first line starts with a capital letter, has at most 72 characters and no full stop at the end.
- The second line is empty.
- Once the engine can search, a commit that changes how it plays carries a line `Bench: <node count>`.
- Commits written with an AI assistant carry a `Co-Authored-By` line that says so.
