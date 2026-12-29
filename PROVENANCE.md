# Provenance

Where each technique in this repository comes from. Techniques are implemented from papers and prose descriptions. No other engine's source code is read to implement a feature. The sourcing rules are in section 5 of [docs/standards.md](docs/standards.md).

The code is written by an AI model. The sources named here are the published origins of the ideas, which the model knew from its training; the papers were not opened again while the code was written.

| Technique | Where it is used | Source |
|---|---|---|
| Rules of chess | `calvin-core` | FIDE Laws of Chess |
| Sets of squares as 64-bit integers (bitboards) | `bitboard.rs` | Common technique, described on the Chess Programming Wiki, "Bitboards" |
| Attack lookup by magic multiplication | `attacks.rs`, `xtask/src/magics.rs` | Pradyumna Kannan, "Magic Move-Bitboard Generation in Computer Chess" (2007) |
| Legal move generation from checks and pins | `movegen.rs` | Common technique, described on the Chess Programming Wiki, "Checks and Pinned Pieces" |
| Position keys | `zobrist.rs` | Albert Zobrist, "A New Hashing Method with Application for Game Playing" (1970) |
| Random numbers (xorshift64*) | `rng.rs` | Sebastiano Vigna, "An experimental exploration of Marsaglia's xorshift generators, scrambled" (2016), including its shift amounts and multiplier |
| Chess960: castling from any files, and castling rights that name the rook by its file | `castling.rs`, `fen.rs` | FIDE Laws of Chess, Guidelines II; the ways of writing the rights (X-FEN, Shredder-FEN) and castling as the king taking its rook are described on the Chess Programming Wiki, "Chess960" and "Forsyth-Edwards Notation" |
| Position text (FEN) | `fen.rs` | Steven J. Edwards, "Portable Game Notation Specification and Implementation Guide" (1994), section 16.1 |
| Dead positions (insufficient material) | `position.rs` | FIDE Laws of Chess, article 5.2.2 |
| Alpha-beta search | `calvin-search/src/search.rs` | Donald Knuth and Ronald Moore, "An Analysis of Alpha-Beta Pruning" (1975) |
| Searching one move deeper each time (iterative deepening) | `search.rs` | David Slate and Lawrence Atkin, "Chess 4.5: The Northwestern University Chess Program" (1977) |
| Playing out exchanges at the end of the depth (quiescence search) | `search.rs` | Claude Shannon, "Programming a Computer for Playing Chess" (1950). Leaving out captures that lose material, and following only recaptures from some depth on, are known restrictions, described on the Chess Programming Wiki, "Quiescence Search"; the limit of six moves is our own first guess |
| Transposition table | `table.rs` | Richard Greenblatt, Donald Eastlake and Stephen Crocker, "The Greenblatt Chess Program" (1967) |
| Remembering recurring positions separately | `game.rs` | Our own fix for a problem described by Murray Campbell, "The Graph-History Interaction: On Ignoring Position History" (1985). It covers the common case, not all of it |
| Sharing the table without locks | `table.rs` | Robert Hyatt and Timothy Mann, "A Lock-less Transposition Table Implementation for Parallel Search Chess Engines" (2002) |
| Network with two views of the board | `kira-net` | Yu Nasu, "Efficiently Updatable Neural-Network-based Evaluation Functions for Computer Shogi" (2018) |
| Learning from self-play, starting from random numbers | `kira-datagen`, `kira-train` | David Silver and others, "Mastering Chess and Shogi by Self-Play with a General Reinforcement Learning Algorithm" (2017), for the idea. The network and the search are different |
| Training on quiet positions from games | `kira-datagen` | Common practice, described on the Chess Programming Wiki, "NNUE" |
| Gradients by backpropagation | `kira-train/src/model.rs` | David Rumelhart, Geoffrey Hinton and Ronald Williams, "Learning Representations by Back-propagating Errors" (1986) |
| Results that fade with distance | `kira-train/src/example.rs` | Common in reinforcement learning as discounting: Richard Sutton and Andrew Barto, "Reinforcement Learning: An Introduction" |
| Adam optimiser | `kira-train/src/adam.rs` | Diederik Kingma and Jimmy Ba, "Adam: A Method for Stochastic Optimization" (2014), including its suggested constants |
| A share of the clock to aim for and a hard limit (two time limits) | `calvin-search/src/limits.rs` | Common technique, described on the Chess Programming Wiki, "Time Management" |
| Less time for a move that has long been the best, more when the score falls | `search.rs` | Common techniques, described on the same page. The amounts were chosen from our own measurements and games (`docs/journal.md`) |
| Asking later moves only whether they beat the first (principal variation search) | `search.rs` | Judea Pearl, "Scout: A Simple Game-Searching Algorithm with Proven Optimal Properties" (1980); Tony Marsland and Murray Campbell, "Parallel Search of Strongly Ordered Game Trees" (1982) |
| Looking for the score near that of the last depth first (aspiration windows) | `search.rs` | Common technique, described on the Chess Programming Wiki, "Aspiration Windows"; the width, its growth and the depth it starts from are our own first guesses |
| Trying again first the quiet moves that ended searches at the same depth (killer moves) | `search.rs` | Common technique, described on the Chess Programming Wiki, "Killer Heuristic" |
| Trying the remembered move before putting the others in order (staged move ordering) | `search.rs` | Common technique, described on the Chess Programming Wiki, "Move Generation", under staged generation |
| Ordering quiet moves by how often they ended searches (history) | `search.rs` | Jonathan Schaeffer, "The History Heuristic" (1983). Counting against moves tried in vain, and the update that keeps a count within bounds, are common techniques described on the Chess Programming Wiki, "History Heuristic". Halving the counts from one move of a game to the next is a common way to let old ones fade; that half is right for Calvin was measured (`docs/journal.md`) |
| Passing the turn to see whether a position needs a full search (null move) | `search.rs`, `position.rs` | Chrilly Donninger, "Null Move and Deep Search" (1993). Not asking it with only king and pawns is a common restriction against zugzwang, described on the Chess Programming Wiki, "Null Move Pruning", as are asking it only when the evaluation is at least beta and a reduction that grows with depth; the numbers are ours |
| Not searching a position near the end of the depth whose evaluation is far above the target (reverse futility pruning) | `search.rs` | Common technique, described on the Chess Programming Wiki, "Reverse Futility Pruning". The margin was chosen from our own measurements (`docs/journal.md`), the depth it starts from is our own first guess |
| Leaving out quiet moves near the end of the depth, those late in the order (late move pruning) and all of them when the evaluation is far below the target (futility pruning) | `search.rs` | Common techniques, described on the Chess Programming Wiki, "Futility Pruning". The numbers are our own first guesses |
| Searching a remembered move deeper when all others are much worse (singular extension), and leaving a position when several moves are good enough (multi-cut) | `search.rs` | Common techniques, described on the Chess Programming Wiki, "Singular Extensions" and "Multi-Cut". The margin and the least depth were chosen from our own games (`docs/journal.md`) |
| Leaving out moves that lose material near the end of the depth (pruning by exchange evaluation) | `search.rs` | Common technique, described on the Chess Programming Wiki, "Static Exchange Evaluation". How much may be lost is our own first guess, in units of Kira's pawn |
| Searching a position with no remembered move a ply less deeply (internal iterative reductions) | `search.rs` | Common technique, described on the Chess Programming Wiki, "Internal Iterative Reductions". The depth it starts from is our own first guess |
| Asking whether the evaluation is better than two plies before (improving) | `search.rs` | Common technique, described on the Chess Programming Wiki, "Improving". How much the other rules make of it is our own first guess |
| Searching moves late in the order less deeply (late move reductions) | `search.rs` | Common technique, described on the Chess Programming Wiki, "Late Move Reductions", as is the logarithmic form. When and by how much are our own first guesses |
| Looking one move further in check (check extension) | `search.rs` | Common technique, described on the Chess Programming Wiki, "Check Extensions" |
| Adding up the captures on one square without playing them (static exchange evaluation) | `calvin-search/src/exchange.rs` | Common technique, described on the Chess Programming Wiki, "Static Exchange Evaluation". The piece values are Kira's |
| Trying captures of the most valuable piece first, and losing captures late | `search.rs` | Common technique, described on the Chess Programming Wiki, "MVV-LVA" and "Move Ordering" |
| Ordering captures by how often they ended searches (capture history) | `search.rs` | Common technique, described on the Chess Programming Wiki, "History Heuristic" |
| Talking to chess programs | `calvin` | The Universal Chess Interface specification |
| Counting moves to check the rules (perft) | `perft.rs` | Chess Programming Wiki, "Perft" |

## Numbers

| Numbers | Where | Origin |
|---|---|---|
| Magic numbers | `magic_numbers.rs` | Found by `cargo xtask find-magics`, our own search from fixed seeds |
| Position key numbers | `zobrist.rs` | Computed at compile time by our own generator from a fixed seed |
| Network weights | `kira-net` | Random, from our own generator and a fixed seed |
| Positions for `bench` | `bench_positions.rs` | Found by `cargo xtask find-bench-positions`, in our own self-play games from fixed seeds |
| Piece values | `calvin-search/src/piece_values.rs` | Read out of Kira by `cargo xtask find-piece-values`: how much worse Kira thinks a player stands without the piece, averaged over 4,038 positions from our own self-play games. A test fails if they are not those of the engine's network |
| Training settings | `train.rs`, `game.rs` | Our own first guesses |
| Time management constants | `limits.rs` | Our own first guesses, to be tuned in build step 5 |
| Test openings | `openings/8moves_v3.pgn` | Published set, used only to start test matches, never in the engine or its training: [official-stockfish/books](https://github.com/official-stockfish/books) at commit `37751b0`, CC0-1.0. SHA-256 `5835239f88cc2c7511b177c32392a69f3ede21819cf0616f80a7f907cd21d17e` |
| Drawings of the chess pieces | `web/pieces/` | By Colin M. L. Burnett (Cburnett), from [Wikimedia Commons](https://commons.wikimedia.org/wiki/Category:SVG_chess_pieces/Standard_transparent), 2026-12-26, unchanged. He offers them under several licences; used here under the BSD 3-clause one. Only on the web page, never in the engine |
| Expected move counts | `tests/data/perft.txt` | Published counts, Chess Programming Wiki, "Perft Results" and "Chess960 Perft Results". Used only in tests |

## Opponents

Other engines Calvin has played against, in test matches only (decision 42). Nothing of theirs is copied into Calvin or used in its training.

| Engine | Versions | Licence | From | Used in |
|---|---|---|---|---|
| Lynx, by Eduardo Cáceres | 0.13.0, 0.16.0, 0.19.0, 1.3.0, 1.5.0, 1.7.0 | MIT | [GitHub releases](https://github.com/lynx-chess/Lynx/releases), Linux programs, checked by SHA-256 | `results/outside-yardstick-2026-12-21.txt` |
| Blunder, by Christian Dean | 5.0.0, 7.1.0, 8.0.0 | MIT | [GitHub releases](https://github.com/deanmchris/blunder/releases), Linux programs, checked by SHA-256 | `results/outside-yardstick-2026-12-21.txt` |
| Zahak, from the `amanjpro` account | 6.2, 8.0 | MIT | [GitHub releases](https://github.com/amanjpro/zahak/releases), Linux programs, checked by SHA-256 | the game review, from 2026-12-23 (`results/game-review-tool/`) |
| Tcheran, from the `jgilchrist` account | 6.0, 7.0 | AGPL-3.0 | [GitHub releases](https://github.com/jgilchrist/tcheran/releases), Linux programs, checked by SHA-256 | the game review, from 2026-12-23 (`results/game-review-tool/`) |

## Analysis

Programs used to judge Calvin's games after they are played (decision 45). Their evaluations never become training data, never go into the engine, and are never used to tune anything directly.

| Program | Version | Licence | From | Used for |
|---|---|---|---|---|
| Stockfish | 19 (`stockfish-windows-x86-64-universal` here, SHA-256 `3c8bf1f9ea66a09350a40df4f632288285ac206d99f33ab5842c408fc30b48a7`; `stockfish-linux-x86-64-universal` on servers, SHA-256 `9defc0d4e55d49c65a6d042f3e571a39fcea499ade6dbe741b53b8c65e03611f`) | GPL-3.0 | [GitHub releases](https://github.com/official-stockfish/Stockfish/releases/tag/sf_19) | Finding and classifying Calvin's mistakes: `results/game-review-2026-12-21/` |
| python-chess | 2.0.0 | GPL-3.0 | PyPI | Running Stockfish and reading games in the review scripts |
