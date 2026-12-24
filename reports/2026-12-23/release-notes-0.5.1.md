Calvin 0.5.1 plays Chess960, the game that begins with the back row shuffled. Calvin is a chess engine written in Rust whose evaluation is learned entirely from games it plays against itself, starting from random numbers. It is written with an AI assistant: the code is written by Claude, an AI model made by Anthropic, under the direction of David Moore.

## What is new

- **Chess960,** also called Fischer Random, made as a fun distraction from the main work. Chess programs turn it on with the option `UCI_Chess960`. Positions may be given in either of the two usual notations (X-FEN and Shredder-FEN).
- **Not yet reliable in Arena.** Arena has a way of its own to write castling in Chess960. Calvin now reads it, but we have not confirmed what Arena accepts in return, and a game there may end with "illegal move". Normal chess in Arena is not affected.
- **A list of the quirks of other programs,** [`docs/quirks.md`](https://github.com/kunwon1/calvin/blob/v0.5.1/docs/quirks.md), for anyone who runs into the same ones.

**Normal chess is unchanged.** The network, the search and the piece values are those of [0.5.0](https://github.com/kunwon1/calvin/releases/tag/v0.5.0), and `calvin bench` looks at exactly the same positions. The estimate of about 2950 ± 45 on the scale of the CCRL Blitz list was made with 0.5.0 and was not measured again.

## What was checked

- Four published sets of Chess960 positions give the right number of legal moves.
- Calvin and python-chess found the same legal moves in 112,624 positions, from games that began in all 960 starting positions.
- 40 games against itself had no illegal move, crash or loss on time.

**Its strength at Chess960 has not been measured.** Its network has only seen games from the normal start, so expect it to be weaker there, most of all in the opening.

**Known weaknesses** at normal chess are those of 0.5.0.

## The programs

| File | For |
|---|---|
| `calvin-v0.5.1-windows-x86-64.zip` | Windows, any 64-bit Intel or AMD processor |
| `calvin-v0.5.1-linux-x86-64.tar.gz` | Linux, the same processors |
| `SHA256SUMS` | Fingerprints of both, to check a download |

Calvin is a UCI engine: add the program to a chess GUI such as Cute Chess or Arena. The network is built in; no other files are needed. `calvin bench` should print 1567227 nodes.

Both are built by the release workflow from the commit tagged `v0.5.1` with Rust 1.100.1. Licence: GPL-3.0-or-later.
