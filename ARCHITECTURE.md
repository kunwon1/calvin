# Architecture

This describes the code as it is. [`PLAN.md`](PLAN.md) section 3 describes where it is going.

| Crate | What it does | Depends on |
|---|---|---|
| `calvin-core` | The rules of chess | Nothing |
| `calvin` | The engine program: talks to chess programs and picks moves | `calvin-core` |
| `xtask` | Project automation; not part of the engine | Both |

There are no third-party crates.

## calvin-core

- **`Position`** holds the whole state of a game: the pieces, whose turn it is, castling and en passant rights, the move counters and a 64-bit key. The pieces are stored twice, as sets of squares (`Bitboard`) for generating moves and as an array for finding what is on one square. Test builds check after every move that the two agree.
- **`Position::legal_moves`** produces only legal moves. It first works out which pieces give check and which of the mover's pieces are pinned, and limits every other piece's destinations accordingly. En passant is the exception: it is checked by looking at the board as it would be after the capture.
- **`Position::make`** plays a move and returns an `Undo`; **`Position::unmake`** takes it back.
- **En passant rights are kept only if the capture is legal.** Positions that differ only in a right nobody can use are the same position under the repetition rule, so they get the same key.
- **`attacks`** answers "what does this piece attack from here?". Bishops, rooks and queens use lookup tables indexed by magic multiplication. The tables are computed at compile time, and a bad magic number is a compile error.
- **`Position::from_str`** reads a position's text and refuses any that no game could produce in piece numbers. That bounds the number of legal moves, so `MoveList` can be a fixed-size array.

## calvin

`run` reads lines, `Command::parse` turns each into a `Command`, and `Engine::handle` carries it out. All three take plain readers, writers and strings, so the tests run the engine without a process.

Bad input never stops the engine. It is reported as an `info string` line and leaves the state unchanged.

## How it is tested

- **Move counts** for six positions are compared with published ones.
- **A second move generator** in `calvin-core/tests/reference.rs`, which shares no code or method with the real one, must agree with it at every step of random games.
- **Random games** check that taking back a move restores the position exactly and that text forms survive a round trip.
- **A fuzz run** feeds damaged positions and commands to the parsers.
- **Self-play** under an independent referee catches crashes, illegal moves and lost time.
