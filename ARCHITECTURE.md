# Architecture

This describes the code as it is. [`PLAN.md`](PLAN.md) section 3 describes where it is going.

| Crate | What it does | Depends on |
|---|---|---|
| `calvin-core` | The rules of chess | Nothing |
| `calvin-search` | Looking ahead: search, transposition table, time management | `calvin-core` |
| `kira-net` | Kira, the evaluation network | `calvin-core` |
| `calvin` | The engine program: talks to chess programs and puts the parts together | All of the above |
| `xtask` | Project automation; not part of the engine | `calvin`, `calvin-core` |

There are no third-party crates.

## calvin-core

- **`Position`** holds the whole state of a game: the pieces, whose turn it is, castling and en passant rights, the move counters and a 64-bit key. The pieces are stored twice, as sets of squares (`Bitboard`) for generating moves and as an array for finding what is on one square. Test builds check after every move that the two agree.
- **`Position::legal_moves`** produces only legal moves. It first works out which pieces give check and which of the mover's pieces are pinned, and limits every other piece's destinations accordingly. En passant is the exception: it is checked by looking at the board as it would be after the capture.
- **`Position::make`** plays a move and returns an `Undo`; **`Position::unmake`** takes it back.
- **En passant rights are kept only if the capture is legal.** Positions that differ only in a right nobody can use are the same position under the repetition rule, so they get the same key.
- **`attacks`** answers "what does this piece attack from here?". Bishops, rooks and queens use lookup tables indexed by magic multiplication. The tables are computed at compile time, and a bad magic number is a compile error.
- **`Position::from_str`** reads a position's text and refuses any that no game could produce in piece numbers. That bounds the number of legal moves, so `MoveList` can be a fixed-size array.

## calvin-search

- **`Search::run`** searches one move deep, then two, and so on until a limit is reached, so there is always an answer ready. Each round is an alpha-beta search.
- **`Evaluator`** is the plug for an evaluation: one method that gives a number for a position. The search does not depend on Kira.
- **At the end of the depth, exchanges are played out.** The first capture may be any; after it, only captures on the square where the last move landed. The usual way to keep this step small is to skip captures that lose material, which takes piece values, and Calvin has none until it learns them.
- **Moves are ordered** by one rule: the move remembered from an earlier search first, then captures and promotions, then the rest. Order affects speed, not results.
- **`TranspositionTable`** remembers searched positions. Its entries are pairs of atomic integers, and a pair whose halves come from different writes does not match any position, so threads can share it without locks or `unsafe`.
- **`Score`** keeps evaluations and checkmates apart, so no evaluation can outrank a checkmate.
- **`Clock::budget`** shares out the time left. No move may use more than an eighth of what is left, so the clock recovers instead of running dry. The constants are our own first guesses.

The search is deterministic: without a time limit, the same position, limits and table contents give the same result on every machine.

## kira-net

A network with two views of the board, one from each player's side, 32 numbers in its hidden layer for each view, and one output. All arithmetic is on integers. For now its weights are random numbers from a fixed seed, and it works out every position from scratch.

## calvin

`run` reads lines, `Command::parse` turns each into a `Command`, and `Engine::handle` carries it out. They take plain readers, writers and strings, so the tests run the engine without a process.

Each search has its own thread, so the engine can answer `isready` and obey `stop` meanwhile. Every other command waits for the search to end.

Bad input never stops the engine. It is reported as an `info string` line and leaves the state unchanged.

`bench` searches fixed positions, taken from our own random games, to a fixed depth. The number of positions it looks at is the engine's fingerprint: see `CONTRIBUTING.md`.

## How it is tested

- **Move counts** for six positions are compared with published ones.
- **A second move generator** in `calvin-core/tests/reference.rs`, which shares no code or method with the real one, must agree with it at every step of random games.
- **Random games** check that taking back a move restores the position exactly and that text forms survive a round trip.
- **A search without shortcuts** in `calvin-search/tests/minimax.rs` tries every move, and alpha-beta must give exactly the same score.
- **Forced checkmates** from our own random positions, confirmed by a separate solver, must be found in exactly the right number of moves with an evaluation that wants to lose.
- **A fuzz run** feeds damaged positions and commands to the parsers.
- **Games against the previous build** under an independent referee catch crashes, illegal moves and lost time.
