# Standards

The rules the project holds itself to: what Calvin may know, where code and data may come from, how the Rust is written, how it is tested and how strength is measured. The order of work is in [`PLAN.md`](../PLAN.md); who decided what, and when, is in [`decisions.md`](decisions.md).

Until 2026-12-21 these were sections 4 to 11 of `PLAN.md`. The section numbers are kept, because results and reports refer to them.

## 4. Zero-knowledge evaluation

**There is no hand-written evaluation, at any stage.**

- **Rules are built in.** Calvin's move generator is the interface that only permits legal moves. The rules are not learned, because search needs an exact implementation of them to look ahead at all.
- **Everything else is learned from our own simulations.** No public datasets, no pre-trained networks, no borrowed evaluation or probability tables. Kira starts as random numbers. Calvin plays itself, the rules decide who won, Kira is trained to predict the result, and the loop repeats.
- **Piece values inside the search are learned too, and the search may use them** (decision 47). Ordering captures, judging exchanges and following every capture at the leaves all need to know what the pieces are worth. Calvin never takes those numbers from a book or from a person. It reads them out of Kira (`cargo xtask find-piece-values`, again for every new network) or tunes them on the results of its own games, as it tunes every other number, and the code that produces them is kept in the repository.
- **Expect a slow start.** Random play seldom reaches checkmate, so early games are mostly draws and carry little signal.
- **Scope.** "Zero" covers what Kira knows. The search techniques are human-designed algorithms.

## 5. Sourcing rules and licensing

### 5.1 Clean room as an internal standard

**Clean room is the standard we hold ourselves to, not a claim we make.** Publicly we do not use the words. The README describes what was actually done and points to the provenance log.

The reason: the code is written by an AI model trained on public text, which includes open-source chess engines. It writes from algorithm descriptions and does not reproduce any engine's source, but it cannot certify it has never seen them, as a formal clean-room team would.

Rules:

1. **No external chess code.** Nothing copied, ported or translated from any engine, trainer or chess library. No chess crates as dependencies.
2. **No external chess data.** No training sets, pre-trained networks, opening books, endgame tablebases, tuned parameter values, piece-square tables, magic numbers or hash keys from elsewhere. Every constant in the repository is derived or tuned by our own code, and that code is kept in the repository.
3. **Sources we work from:** the rules of chess, published papers, and prose descriptions of techniques. We do not read other engines' source to implement a feature.
4. **Provenance log.** Each technique gets a line in `PROVENANCE.md` naming the paper or description it was implemented from.

Consequences: no Syzygy tablebases in the engine, in games, in training or in tuning; they may only test our own tablebases, from outside (decisions 7 and 62). A general training framework is tooling, not chess data, and may be adopted when our own trainer becomes the limit, as long as it trains only on our own games (decision 48).

**Test openings: trust overrides the sourcing rule (decided 2026-12-19).** Levy uses standard published opening sets to start test games, because that is the choice that is best for community trust: our results are then comparable with everyone else's. This overrides the earlier decision that test openings come from our own generator. They never enter the engine and never touch training: self-play games that produce Kira's training data start from positions made by our own generator, with no external opening set involved.

### 5.2 What sits outside the line

| Thing | Status | Why |
|---|---|---|
| Rust compiler and standard library | Allowed | General tooling |
| A general training framework, such as `bullet` | Allowed later, as tooling (decision 48) | Trains only on Calvin's own games; no network or data comes with it |
| fastchess as match runner | Allowed | Test tool, never linked or shipped |
| Other engines as opponents | Allowed | Measuring, not borrowing. Their games are never training data |
| Published move-count (perft) reference numbers | Allowed | Mathematical facts used only to check move generation |
| Standard published test opening sets | Used, harness only | Best for trust; never in the engine, never in training data |
| UCI protocol | Allowed | A public interface specification |
| Our own CPU trainer | In use | Stays the reference, and the only trainer until it is the limit |

### 5.3 Licence

- **GPL-3.0-or-later.** Copyright holder: **David Moore**.
- The additional permission once planned for NVIDIA's libraries is not needed: the CUDA port is dropped (decision 48).

## 6. Rust standards

**Calvin is to be an exemplar of correct, standards-compliant Rust.** No safety feature of the language is switched off if there is any way to avoid it.

### 6.1 Deviation policy

**A deviation from these standards is allowed only when there is no other alternative.**

- **The compliant version is always written first.**
- **Every deviation is recorded in two places**, with no exceptions:
  1. **`DEVIATIONS.md`** at the repository root, the single register. Each entry has an identifier (`DEV-001`, …), the rule broken, the file and item, the alternatives tried and why each failed, the measurements where speed is the reason, and who approved it and when.
  2. **A comment at the code site** carrying the same identifier and a one-line reason. For `unsafe` this sits beside the `// SAFETY:` comment: one explains why the code is sound, the other why it was allowed to exist.
- **CI checks both directions.** Every `unsafe` block, lint exception and coverage exclusion must carry an identifier that exists in the register, and every register entry must point at code that still exists. Removed deviations are marked retired, not deleted.
- **The register exists from the first commit and starts empty.**
- **Pre-approved places.** David has approved `unsafe` in advance in three places: array lookups in move generation and evaluation; the transposition table shared across threads; and vector instructions in Kira's inference. (A fourth, the GPU binding, lapsed with decision 48.) No further sign-off is needed there. Pre-approval does not waive the no-alternative test or the registration.
- **In those three, a measured speed loss counts as "no alternative".** The procedure:
  1. Build the safe version and make it as fast as safe code allows.
  2. Build the `unsafe` version behind the same interface.
  3. The `unsafe` version must **pass an SPRT match** against the safe version: it must win more games, not merely run faster. A benchmark alone does not justify a deviation. Both the match result and the benchmark numbers go in the register entry.
  4. Only then does the `unsafe` version become the default. The safe version stays in the tree as a build option and as the reference the `unsafe` one is tested against.
- **Anywhere else**, speed does not qualify, and a deviation needs David's explicit approval as well as the written case.

### 6.2 What is banned

Enforced by the compiler or linter, not by convention:

| Banned | Enforced by | What we do instead |
|---|---|---|
| `unsafe` in any form | `unsafe_code = "forbid"` in every crate | Safe code |
| Unchecked indexing and arithmetic | Follows from the `unsafe` ban | Types with compiler-known ranges, fixed-size arrays, iterators |
| `transmute`, raw-pointer casts | Follows from the `unsafe` ban | `From` / `TryFrom`, byte-conversion methods |
| `static mut`, unsynchronised shared state | Follows from the `unsafe` ban | `const` tables, `LazyLock`, atomics |
| Lossy `as` casts | Clippy cast lints | `From`, `TryFrom`, explicit `wrapping_*` / `checked_*` / `saturating_*` |
| `unwrap`, `expect`, `panic!`, panicking indexing on outside input | Clippy restriction lints in input-handling crates | `Result` with real error types, exhaustive `match` |
| Blanket `#[allow(...)]` | Clippy `allow_attributes` lints | `#[expect(lint, reason = "...")]`, registered as a deviation |
| Nightly-only features | Pinned stable toolchain | Stable Rust only |
| Silent integer overflow | Overflow checks on in all profiles, including shipped builds (measured, decision 56) | Arithmetic with the intended behaviour stated |

### 6.3 Safe designs for the three hot spots

- **Array lookups.** `Square`, `Piece`, `Colour` and similar are small enums, and tables are fixed-size arrays indexed by those types, so the compiler can prove most accesses in range and remove the check itself. Where it cannot, the check stays.
- **Shared transposition table.** The classic design relies on deliberate data races, which Rust treats as undefined behaviour. We store entries in atomics and validate each read against its key. Fully safe and essentially free.
- **Vector instructions.** Rust's portable vector library is still nightly-only, so it is out. Kira's inference is written as plain loops over fixed-size arrays, shaped so the compiler vectorises them itself, and we ship a separate binary per CPU level. CI inspects the generated code for the hot loops so a compiler upgrade cannot silently lose the vectorisation. Explicit vendor intrinsics are the `unsafe` alternative that would go through 6.1; which of them recent Rust allows without `unsafe` must be checked against the official documentation at that point.

Expected price: single-digit to low-double-digit percent in speed, worth a handful of Elo. That is a guess. Each comparison is logged in `PERFORMANCE.md`, so the cost of safety is documented.

### 6.4 The GPU binding: dropped

A crate `kira-cuda`, our own CUDA kernels behind a safe wrapper, was planned here as the one place where `unsafe` would be allowed. It was dropped on 2026-12-21 (decision 48) before any of it was written: the CPU trainer is far faster than the networks need, and a general training framework is the better tool when that changes. No crate in the workspace permits `unsafe`.

### 6.5 Toolchain and hygiene

- **Edition 2024.** Toolchain pinned in `rust-toolchain.toml`; minimum supported version declared and tested in CI.
- **Formatting:** `rustfmt` defaults, checked in CI.
- **Linting:** one shared `[workspace.lints]` table. Clippy `all` and `pedantic` at deny level, plus the restriction lints in 6.2. Warnings fail CI.
- **Dependencies:** the engine has **zero third-party crates**, only the standard library: that is `calvin-core`, `calvin-search`, `kira-net` and `calvin`, and `cargo xtask dependencies` checks it. Tooling that never ships in the engine (`xtask`, `levy`, and the trainer and generator if they need it) may use third-party crates (decision 49), each one checked by `cargo-deny` for licence and advisories. `Cargo.lock` is committed.
- **Licensing hygiene:** `LICENSE` file, SPDX identifier in every source file, REUSE-compliant layout.
- **Versioning:** Semantic Versioning, a Keep-a-Changelog changelog, signed release tags.
- **Repository documents:** `README`, `CONTRIBUTING`, `ARCHITECTURE.md`, `PROVENANCE.md`, `DEVIATIONS.md`, `PERFORMANCE.md`.
- **Platforms:** developed on Windows; Linux built and tested in CI; macOS tested in a workflow of its own that nothing waits for (decision 60).

### 6.6 Design rules

Following the Rust API Guidelines:

- **Make illegal states unrepresentable.** Newtypes for `Square`, `File`, `Rank`, `Piece`, `Colour`, `Bitboard`, `Move`, `Score`, `Depth`.
- **Standard traits** wherever they make sense; `Display` and `FromStr` for anything with a text form.
- **Errors are types.** Each crate has an error enum implementing `std::error::Error`. Nothing typed by a GUI or a user can crash the engine.
- **`#[must_use]`** on results and pure functions. **`const fn`** for table construction, so lookup tables are computed at compile time by our own code.
- **Standard naming**, private fields, small public surface.
- **Concurrency:** scoped threads, channels and atomics from the standard library. No global mutable state.
- **Determinism:** our own seeded random number generator; a single-threaded search is bit-for-bit reproducible.

### 6.7 Workspace layout

| Crate | Contents | `unsafe` |
|---|---|---|
| `calvin-core` | Board, pieces, moves, move generation, position text format | Forbidden |
| `calvin-search` | Alpha-beta, transposition table, time management | Forbidden |
| `calvin` (binary) | UCI front-end, `bench` | Forbidden |
| `calvin-web` | Calvin for the web page in `web/`: the rules and Calvin's moves as plain text | Forbidden |
| `kira-net` | Network definition and inference | Forbidden |
| `kira-datagen` | Self-play game generator | Forbidden |
| `kira-train` | CPU reference trainer, optimiser, export | Forbidden |
| `levy` | Testing harness | Forbidden |
| `milton` (later, if built) | Endgame tablebase generator and prober | Forbidden |
| `xtask` | Project automation in Rust. Every check is a task here. Jobs that run on a rented server may be shell scripts, from one template with parameters (decision 54) | Forbidden |

## 7. Testing

**Everything has tests where a test is possible, CI enforces it, and git hooks catch problems before CI does.**

### 7.1 Rules

- **No code without tests.** A change that adds or alters behaviour includes its tests in the same commit.
- **Coverage floor, enforced in CI.** Starting numbers: 95% for `calvin-core` (the rules of chess, where a bug is silent and fatal) and 90% for the workspace overall, to be adjusted once real code exists.
- **Coverage ratchet.** Coverage may not go down from one commit to the next.
- **Mutation testing.** A scheduled job plants small bugs and reports any that no test catches. Survivors are treated as missing tests.
- **Every bug gets a regression test first**, written before the fix.
- **Where a test is not possible, say so in the code**, as a registered deviation. Known case: timing-dependent clock handling.
- **Tests are deterministic.** Fixed seeds, no dependence on wall-clock time or machine speed.

### 7.2 Kinds of test

- **Unit, integration and doc tests.** Every documentation example is compiled and run.
- **Move-count (perft) suite** as the correctness oracle for the rules.
- **Property-based tests** with our own generator: make-then-unmake returns the identical position; text forms round-trip; incremental network state equals a from-scratch recomputation; hash keys match a from-scratch hash.
- **Forced-checkmate positions** from our own generator, for the search.
- **Fuzzing** of the two parsers that receive outside input (UCI commands and position strings).
- **Debug assertions** on internal invariants, active in all test builds.
- **Miri** on the safe crates; **thread sanitiser** on the multi-threaded search.
- **Documentation:** every public item documented; the documentation build has no warnings.

### 7.3 One definition of "passes"

Every check is a subcommand of the project's own `xtask` tool. The hooks and CI call the same subcommands, so "passes locally" and "passes in CI" cannot drift apart.

### 7.4 Git hooks

Hooks live in a committed `.githooks/` directory, switched on by `cargo xtask install-hooks`. No external hook framework.

| Hook | Runs | Budget |
|---|---|---|
| `pre-commit` | Format check, Clippy at deny level, unit and doc tests for the crates touched, licence-header check, deviation-register check, no stray debug output | Under a minute |
| `commit-msg` | Commit message format; `bench` fingerprint present when engine behaviour changes | Instant |
| `pre-push` | Everything CI's main job runs: full tests, perft suite, documentation build, dependency checks, coverage floor and ratchet | A few minutes |

Hooks can be bypassed locally, so CI stays the authority. Branch protection on the main branch requires every CI job to pass.

### 7.5 CI checks

Required on every push:

- format check; Clippy at deny level; documentation build;
- tests on Linux and Windows (macOS too, but not required: decision 60); minimum-supported-version build;
- builds for each CPU level (baseline, AVX2, AVX-512, ARM64);
- coverage floor and ratchet;
- `cargo-deny`; licence-header check; deviation-register check;
- Miri job; fuzz smoke run; thread-sanitiser job;
- `bench` fingerprint matches the number declared in the commit message;
- a short sanity match against the previous build (catches crashes, illegal moves, time losses);
- the engine's dependency tree contains no crate that permits `unsafe`;
- the vectorisation check from 6.3.

Scheduled, because they are slow: mutation testing (not built yet) and long fuzzing runs, each with a new seed (issue 3).

Release workflow: tagged, signed binaries with the network built in. Each release adds its measured rating to `docs/strength.txt`, and `cargo xtask chart` draws the chart in `README.md` from it.

## 8. Measuring strength

- **SPRT** (sequential probability ratio test) is the gate. New plays old until a statistical test accepts or rejects the change, using as few games as possible. No change merges on intuition.
- **What is gated:** every search change, every new Kira network, every speed-based deviation. A change that should not alter strength (a fix, a simplification, a speed-up) is gated too, by a test that it loses nothing.
- **Runner: fastchess.** It is the match manager Stockfish's testing network uses. An exact released version is pinned and recorded with every result. Levy drives it and never referees games itself.
- **Search and engine changes are tested on the clock** (decision 52): 8 seconds plus 0.08 a move, one thread, Hash 16, each opening played twice with colours swapped; a large or risky change is confirmed at 40 plus 0.4. A fixed number of positions a move hides what a change costs in speed and says little about pruning, which pays off with depth, so it is used only to compare networks in the same engine, or as a quick first look that decides nothing.
- **Bounds:** SPRT [0, 10] for gains while Calvin is below about 2800 on the CCRL Blitz scale, [0, 5] after; [-5, 0] for changes that should lose nothing. Results are recorded with the wins, draws and losses of game pairs (the pentanomial count), which fastchess reports.
- **Adjudication:** the conventional thresholds, now that `score cp` means centipawns (issue 4): lost after three moves in a row at six pawns down if the other side agrees; drawn from move 34 after eight moves in a row within 20 centipawns of level. Not where the end of the game is what is tested, such as the clock in long games (`adjudicate=no`), and not in the matches of learning rounds.
- **Test openings:** a standard published opening set, pinned to an exact version and named with every result: `8moves_v3` (decision 32), kept in `openings/` with its source and checksum in PROVENANCE.md.
- **Levy's job:** run every match that decides something, between two networks or between two builds of the engine, and record the result with its full context: the command, the runner's version, the openings, the time control, the hardware, and each build's `bench` count. No deciding match is run by hand. It is written as a worker that takes a job and returns a result file, so it can run on other machines.
- **Levy stays thin.** OpenBench is the community-standard framework for running and publishing SPRT tests. The path is Levy on this machine now, and a standard OpenBench instance once results are published or more machines join. This needs a `bench` command and a build entry point OpenBench can call.
- **Parameter tuning:** automated tuning (SPSA) of the search's numbers on our own games, from the point the roadmap gives; this is also how piece values for the search may be found (decision 47).
- **Absolute rating:** periodic matches against engines of known rating (decision 42). First done 2026-12-21: four versions of Lynx and three of Blunder, 100 games each at the CCRL Blitz time control, put 0.3.0 at about 2500 ± 35 on that list's scale (`results/outside-yardstick-2026-12-21.txt`). Since 2026-12-21 a Lichess bot plays every release (section 14, item 14). Later, rating-list submission.
- **Game review:** Stockfish judges the moves of Calvin's games, and nothing else (decision 45); the first review is in `results/game-review-2026-12-21/`, and the measures to keep for every network are in [`operations.md`](operations.md), item 22.
- Hosted CI runners are too noisy for Elo measurement. Real SPRT runs happen on David's computer or on rented servers ([`operations.md`](operations.md), section 12.3), never mixing machine types within one timed match.

## 9. Community trust

**Where a choice is between doing something our own way and doing it the way the computer-chess community already trusts, the trusted way wins.**

**Precedence (decided 2026-12-19): when trust conflicts with the sourcing rules, trust wins.** The first case was test openings (5.1). The working reading of how far this goes, to be corrected by David if wrong: it applies to things used around the engine, such as test tools and test data, which never enter the engine or its training. It does not reach into zero knowledge: nothing external is used to produce what Kira learns.

- **AI assistance is stated plainly at the top of the README.** First thing a reader sees. The same statement goes in release notes and any rating-list or tournament submission. Commits written by the assistant carry a co-author line.
- **No "clean room" claim.** Public wording describes what was done and points to `PROVENANCE.md`.
- **Reproducible claims.** Every strength figure comes with the runner version, exact command, opening set, time control, hardware, both engine versions and the full game records.
- **The `bench` fingerprint** in every commit that changes behaviour.
- **Everything published:** source, every Kira network, the training data or the seed to regenerate it, and the test logs.
- **Provenance, deviations and performance logs are public.**
- **Play by the lists' rules.** Read each rating list's or tournament's originality and disclosure rules before submitting, and state how Calvin meets them.
- **Modest claims.** Report what was measured, with error bars, and say what was not tested.

### 9.1 README opening (approved by David 2026-12-19)

> **Calvin is written with an AI assistant.** The code in this repository is written by Claude, an AI model made by Anthropic, under the direction of David Moore, who sets the goals and makes the design decisions.
>
> Calvin is given the rules of chess and nothing else. Its evaluation is learned entirely from games it plays against itself, starting from random numbers. No code or data from other chess engines is copied into it, and `PROVENANCE.md` records the paper or description each technique was implemented from.
>
> We do not call this a clean-room implementation. The AI model was trained on public text, which includes open-source chess engines, so that claim could not be verified.

## 10. Interface

**UCI is the only protocol needed.** Every chess application and test tool speaks it.

- Commands: `uci`, `isready`, `ucinewgame`, `position`, `go` (clock, depth, nodes, move time, infinite), `stop`, `quit`.
- Options: `Hash`, `Threads`, `MultiPV`, `Move Overhead`, `UCI_Chess960`; later `Ponder`.
- Also: a `bench` command that searches fixed positions and prints a node count, used as the behavioural fingerprint of each commit.

## 11. Repository and CI infrastructure

- **Repository:** public from the first commit, on David's personal github.com account, named `calvin`.
- **Hosted runners only.** The self-hosted runner on David's computer (decision 23) was wanted for GPU tests, which went with decision 48. A public repository should not have one without need.
