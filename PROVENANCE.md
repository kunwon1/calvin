# Provenance

Where each technique in this repository comes from. Techniques are implemented from papers and prose descriptions. No other engine's source code is read to implement a feature. The sourcing rules are in section 5 of [PLAN.md](PLAN.md).

The code is written by an AI model. The sources named here are the published origins of the ideas, which the model knew from its training; the papers were not opened again while the code was written.

| Technique | Where it is used | Source |
|---|---|---|
| Rules of chess | `calvin-core` | FIDE Laws of Chess |
| Sets of squares as 64-bit integers (bitboards) | `bitboard.rs` | Common technique, described on the Chess Programming Wiki, "Bitboards" |
| Attack lookup by magic multiplication | `attacks.rs`, `xtask/src/magics.rs` | Pradyumna Kannan, "Magic Move-Bitboard Generation in Computer Chess" (2007) |
| Legal move generation from checks and pins | `movegen.rs` | Common technique, described on the Chess Programming Wiki, "Checks and Pinned Pieces" |
| Position keys | `zobrist.rs` | Albert Zobrist, "A New Hashing Method with Application for Game Playing" (1970) |
| Random numbers (xorshift64*) | `rng.rs` | Sebastiano Vigna, "An experimental exploration of Marsaglia's xorshift generators, scrambled" (2016), including its shift amounts and multiplier |
| Position text (FEN) | `fen.rs` | Steven J. Edwards, "Portable Game Notation Specification and Implementation Guide" (1994), section 16.1 |
| Dead positions (insufficient material) | `position.rs` | FIDE Laws of Chess, article 5.2.2 |
| Alpha-beta search | `calvin-search/src/search.rs` | Donald Knuth and Ronald Moore, "An Analysis of Alpha-Beta Pruning" (1975) |
| Searching one move deeper each time (iterative deepening) | `search.rs` | David Slate and Lawrence Atkin, "Chess 4.5: The Northwestern University Chess Program" (1977) |
| Playing out exchanges at the end of the depth (quiescence search) | `search.rs` | Claude Shannon, "Programming a Computer for Playing Chess" (1950). Following only recaptures is a known restriction, described on the Chess Programming Wiki, "Quiescence Search"; the exact rule is our own |
| Transposition table | `table.rs` | Richard Greenblatt, Donald Eastlake and Stephen Crocker, "The Greenblatt Chess Program" (1967) |
| Sharing the table without locks | `table.rs` | Robert Hyatt and Timothy Mann, "A Lock-less Transposition Table Implementation for Parallel Search Chess Engines" (2002) |
| Network with two views of the board | `kira-net` | Yu Nasu, "Efficiently Updatable Neural-Network-based Evaluation Functions for Computer Shogi" (2018). Without the incremental updates so far |
| Talking to chess programs | `calvin` | The Universal Chess Interface specification |
| Counting moves to check the rules (perft) | `perft.rs` | Chess Programming Wiki, "Perft" |

## Numbers

| Numbers | Where | Origin |
|---|---|---|
| Magic numbers | `magic_numbers.rs` | Found by `cargo xtask find-magics`, our own search from fixed seeds |
| Position key numbers | `zobrist.rs` | Computed at compile time by our own generator from a fixed seed |
| Network weights | `kira-net` | Random, from our own generator and a fixed seed |
| Time management constants | `limits.rs` | Our own first guesses, to be tuned in build step 5 |
| Expected move counts | `tests/data/perft.txt` | Published counts, Chess Programming Wiki, "Perft Results". Used only in tests |
