# Architecture

This describes the code as it is. [`PLAN.md`](PLAN.md) section 4 describes where it is going.

| Crate | What it does | Depends on |
|---|---|---|
| `calvin-core` | The rules of chess | Nothing |
| `calvin-search` | Looking ahead: search, transposition table, time management | `calvin-core` |
| `kira-net` | Kira, the evaluation network, and its files | `calvin-core`, `calvin-search` |
| `calvin` | The engine program: talks to chess programs and puts the parts together | All of the above |
| `calvin-web` | Calvin for a web page: answers one request at a time, with the rules of chess for a page that knows none | `calvin`, `calvin-core`, `calvin-search` |
| `kira-datagen` | Plays Calvin against itself and writes down positions and results | `calvin-core`, `calvin-search`, `kira-net` |
| `kira-train` | Finds the weights that best predict the results | `calvin-core`, `kira-datagen`, `kira-net` |
| `levy` | Runs matches between networks or builds, and whole learning rounds; not part of the engine | `kira-datagen`, `kira-net`, `kira-train` |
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
- **`Evaluator`** is the plug for an evaluation. It can keep notes on each position, so that after a move it only works out what changed. The search does not depend on Kira.
- **At the end of the depth, captures are played out**, on every square, except those that lose material by `exchange`. In check every move is tried. After six moves only captures on the square where the last one landed are followed, because with many queens on the board even trades alone would never end. Only captures and promotions are generated there, so stalemate is not noticed, and checkmate is, because in check every move is. What is found is kept in the table as depth zero.
- **Moves are ordered** in five stages: the move remembered from an earlier search; captures and promotions that do not lose material by `exchange`, the most valuable prize first, then those that ended searches most often; the last two quiet moves that ended a search at the same ply (killer moves); the captures that lose material; the other quiet moves by how often they ended searches and how often they were tried in vain before the one that did (history). The remembered move is tried by itself first, because it is often enough; only then are the others put in order.
- **What a search learned helps the next one.** The counts of captures and other quiet moves are an `Experience`, which `Search::run_with` takes, halves, and adds to. The engine keeps one for the game and forgets it with the table, at a new game or a new network. `Search::run` starts without any, so `bench`, training games and the web page do not depend on earlier searches.
- **Later moves are only asked whether they beat the first** (principal variation search), with a window one point wide, and searched again in full if one does. This holds at the root too.
- **From depth five, the score is first looked for near that of the last depth** (aspiration windows). If it falls outside, the window grows on that side and the depth is searched again. Not when several lines are asked for, or when the last score was a checkmate.
- **Shortcuts that change results.** Each was kept because it won a match on the clock against the search without it (`results/server-matches-2026-12-22/`, and `results/` for the later ones). The margins and shares they use are in `numbers.rs`, where tuning sets them:
  - *Reverse futility pruning:* with at most six plies left, a position whose evaluation is above beta by a margin for each of them, a little less if it is improving, is not searched; its score is the evaluation less that margin. Only for windows one point wide, not in check, and not when a checkmate is at stake. It is asked before moves are generated, so stalemate is not noticed there.
  - *Null move:* if passing the turn already scores at least beta in a shallower search, the position is not searched in full. That search is three plies shallower, and one more for every four plies of depth. Asked only when the evaluation is at least beta. Never twice in a row, and no repetition is counted across a pass, because no game gets from one side of it to the other. Not in check, at the root, below depth three, when a checkmate is at stake, or with only king and pawns, where zugzwang makes a pass misleading.
  - *Late move reductions:* quiet moves late in the order are first searched less deeply, and again in full if they surprise. How much less grows with the logarithms of the depth and of the place in the order, and is one ply less in the main line, and a quarter of a ply more, before rounding, if the position is not improving. `Search::without_reductions` turns this off, for the test that a search `n` plies deep finds every checkmate in `n`.
  - *Late move pruning and futility pruning:* with at most six plies left, quiet moves are left out from a place in the order that depends on the plies left (a few, and one more for each ply squared; half as many if the position is not improving), or altogether when the evaluation is below alpha by a margin for each ply and one more. Never the first move, a killer move or a check, and only for windows one point wide, not in check, and not when a checkmate is at stake. The score is then at least alpha, as nothing is known of the moves left out.
  - *Singular extension and multi-cut:* with at least four plies left, if the table's move for the position came with a score that is at least a lower bound, from a search at most three plies shallower, all other moves are first searched to about half the depth, asking only whether one comes near that score. If none does, the table's move is searched a ply deeper. If one does and that is enough for beta too, the position is not searched further. Not when the score is a checkmate, nor further from the root than twice the depth of the search. That inner search neither reads nor writes the table's entry for the position.
  - *Pruning by exchange evaluation:* under the same conditions, a move that loses more than a share of a pawn for each ply left by `exchange`, a smaller share if it takes nothing, is left out.
  - *Internal iterative reduction:* from depth four, a position with no remembered move is searched one ply less deeply.
  - *Improving:* a position is improving if its evaluation is better than two plies before, when the same side was to move, or four if that side was in check then. Reverse futility pruning, late move reductions and late move pruning ask for it.
  - *Check extension:* a position in check is searched one ply deeper.
- **`TranspositionTable`** remembers searched positions. Its entries are pairs of atomic integers, and a pair whose halves come from different writes does not match any position, so threads can share it without locks or `unsafe`.
- **A position that has already come up in the game is remembered separately** from its first time. The board is the same, but a draw by repetition is one step closer, and a score from the first time would hide that.
- **`Score`** keeps evaluations and checkmates apart, so no evaluation can outrank a checkmate.
- **`Clock::budget`** shares out the time left as two limits: a share to aim for, a thirtieth of it plus three quarters of the increment, and a hard limit three times that, never more than a tenth of what is left, so the clock recovers instead of running dry. The constants are our own guesses.
- **`PIECE_VALUES`** says what the pieces are worth, read out of Kira.
- **`Numbers`** holds the numbers of the search that matches can tune, in one table with the values worth trying (`numbers.rs`). Built with the feature `tuning`, the engine offers each as an option of the same name, for OpenBench's tuner; a normal build does not.
- **`exchange`** says who comes out ahead if both sides keep capturing on one square, always with the least valuable piece. It does not see pins or checks. The search uses it to put captures in order and to leave out moves that lose material.
- **When to stop.** A new depth is started only within the part of its share the move deserves, and only if it is expected to finish within the hard limit, at three times as long as the last one took. A move deserves 140% of its share when the best move has just changed, 8% less for each depth the best move has held, down to 44% after twelve, and up to 60% more when the score has fallen over the last two depths. On a fixed time per move, it is always started. The search stops at the hard limit whatever it is doing. If time runs out in the middle of a depth, the best move found so far still counts: the previous best is searched first, so anything that beats it does so at the new depth too. Time does not count until one depth is done, so there is always a searched move.

The search is deterministic: without a time limit, the same position, limits and table contents give the same result on every machine.

## kira-net

A network with two views of the board, one from each player's side, 64 numbers in its hidden layer for each view, and one output. All arithmetic is on integers.

- **`Network::look`** works out both views from nothing; **`Network::follow`** updates them for a move, which changes at most four inputs; **`Network::judge`** turns them into an evaluation.
- **Weights are limited in size**, and a network that exceeds the limits is refused. That is why the sums cannot overflow, and why they can leave out the overflow check that would keep the compiler from using vector instructions. `cargo xtask vectorised` checks that it does use them.
- **A network file** holds a version, the size of the hidden layer and the weights.

The best network from `networks/` is built into Calvin. A test makes sure it is the newest.

## calvin-web and web

- **The page (`web/`) knows no chess.** It draws the board and sends the moves of the game so far to `calvin-web`, which answers with the position, the legal moves, the moves as people write them, the result if there is one and, if asked, Calvin's thoughts and move. All of it is text, one fact on a line.
- **The program is an ordinary one** that reads and writes text, compiled for `wasm32-wasip1`. `web/worker.js` provides the few system functions it asks for. The usual way, functions that the page can call, needs outside crates or `unsafe` attributes.
- **Every request is a run of its own, on one thread.** A running program can only be handed more input by sharing memory between threads, and GitHub's pages do not send the headers browsers want for that. So nothing is remembered from one move to the next.
- **In the first eight plies Calvin picks among its four best moves,** if they are within a quarter of a pawn of the best, so that games differ.
- **`cargo xtask web`** builds it all into `target/web`, with vector instructions, which make it nearly twice as fast.

## kira-datagen

- **A game** starts with eight or nine random moves, then Calvin plays both sides with a fixed number of positions for each move. The rules decide who won.
- **A record** is 32 bytes: the position, what the search thought of it, how the game ended for the player to move and how many moves away the end was. Positions in check, or where the best move captures or promotes, are left out, because the board alone does not show how those stand.
- **A job** is a network, a seed and some numbers. The same job gives the same file on any machine with any number of threads.

## kira-train

- **`Model`** is the network in floating point. `Model::add_gradient` works out how the error changes with every weight. Its test nudges the weights one at a time and measures what happens.
- **`Lessons`** says what to teach: a mix of the search's score and the result of the game. The result fades a little with every move the game still took, so a win soon is worth more than a win far off.
- **`train`** goes through the positions in random order in batches, shares each batch between the processors, moves the weights with the Adam method, and keeps the network from the epoch that did best on games kept aside.
- **The same data gives the same network on every computer.** A batch is always split into 32 parts, however many threads there are, and the parts are added in a fixed order.
- **`Positions`** is where they come from: memory, or `RecordFiles`, which reads them from disk in pieces. Up to 134 million at a time are put in random order, while the ones before are trained on.
- **`export`** rounds the weights to the integers `kira-net` uses. The program reports how much that changes evaluations.

## calvin

`run` reads lines, `Command::parse` turns each into a `Command`, and `Engine::handle` carries it out. They take plain readers, writers and strings, so the tests run the engine without a process.

Each search has its own thread, so the engine can answer `isready` and obey `stop` meanwhile. Every other command waits for the search to end.

Bad input never stops the engine. It is reported as an `info string` line and leaves the state unchanged.

`bench` searches 24 fixed positions, one from each of 24 games of Calvin against itself, to depth 7, the least at which every rule of the search acts. The number of positions it looks at is the engine's fingerprint: see `CONTRIBUTING.md`.

## levy

- **`run_round`** is one round of learning: the best network so far plays games against itself, a new one is trained on them and on the games of every round since the search was fixed (from round 21), and the two play a match. Only a new network that wins the match is kept.
- **`play`** hands the match to fastchess, which plays the games and decides. Levy only reads the decision. A single crash, illegal move or loss on time spoils the match, and so does a network the engine cannot load.
- **`Duel`** is a match on the clock between two builds of the engine, for deciding search and engine changes. `Build::examine` first starts each program, checks that it takes the match's options and records its `bench` count and file fingerprint. A game lost on time counts as lost, as in any timed match, and the result says how many each side lost; a crash or an illegal move still spoils the match. Games that both sides see as over are ended early, unless told otherwise. A result is never overwritten.
- **`Tally`** and **`Scale`** find what Calvin's scores are worth: the score from which it wins half of its own games. `Score::centipawns` uses it to show scores in the usual unit; the search and the training keep the network's own.
- **`Contest`** is a match between two networks in one engine, at a fixed number of positions a move. A learning round uses it with a test, `levy networks` without one.
- **`Endings`** counts how the games of a match ended, and how many draws came from a lead.
- **`finishing`** lets a network play queen against king and rook against king, which are always won, and counts how often it does win.
- **`networks/`** holds every network that won its place. **`results/`** holds a text file for every round, kept or not, and for every match between builds, with everything needed to repeat it.

## How it is tested

- **Move counts** for six positions are compared with published ones.
- **A second move generator** in `calvin-core/tests/reference.rs`, which shares no code or method with the real one, must agree with it at every step of random games.
- **Random games** check that taking back a move restores the position exactly and that text forms survive a round trip.
- **A search without shortcuts** in `calvin-search/tests/minimax.rs` tries every move, extending in check as the real search does, and the real search must give exactly the same score.
- **Forced checkmates** from our own random positions, confirmed by a separate solver, must be found with an evaluation that wants to lose: in exactly the right number of moves with late move reductions switched off, and within two moves more with them on.
- **Updated views** must equal views worked out from nothing after every move of random games.
- **Gradients** must match the measured change in the error.
- **A miniature round of learning** goes from games to a network that plays.
- **A fuzz run** feeds damaged positions and commands to the parsers, and shows the least damage that makes one fail.
- **Games against the previous build** under an independent referee catch crashes, illegal moves and lost time.
