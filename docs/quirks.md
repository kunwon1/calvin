# Quirks of other programs

Where a program that Calvin works with behaves in a way we did not expect, what it broke, and what we do about it. Begun on 2026-12-23 at David's request. Look here before a new match, and when another program reports a fault that Calvin does not see.

Add an entry when one is found: what was seen and in which version, what we do, and where the proof is. Say so if the cause is a guess.

## Chess programs

### Arena 3.5.1

**Chess960 there is not solved yet** (2026-12-23). Use Cute Chess for it until it is.

- **Sends castling as `O-O` and `O-O-O` in Chess960.** UCI has no such move. Calvin ignored the whole line, answered for the position before it, and Arena ended the game with "Illegal move!". *We* read `O-O`, `O-O-O` and the same with zeros. *Proof:* Arena's own debug log, sent by David; a test in `crates/calvin/src/engine.rs` plays such a line.
- **Does not accept every way of writing castling as an engine's move.** What David's games showed:

  | The engine sent | Meaning | Arena |
  |---|---|---|
  | `f8c8`, rook on c8 | king to its rook, and also to where it lands | castled |
  | `b1e1`, rook on e1 | king to its rook, as Chess960 has it in UCI | recorded `Kxe1`, and the two boards differed from then on |
  | `O-O`, `o-o`, `0-0` | | no reaction, the game hung |

  All of this fits a program that wants the king's start and end squares, such as `b1g1`. *We* write that when `UCI_Chess960` is off. **Not yet confirmed by a game.** It cannot be clear when the king starts next to where it lands (f1 to g1), or on it.
- **Does not seem to set `UCI_Chess960`.** The option was off until David ticked it by hand. Leave it off in Arena.
- **Shuffle chess is not Chess960.** Ctrl+Shift+S starts shuffle chess, which has no castling. Chess960 is "New - Chess 960" in the menu, or a right click on the new-game button. F6 (a position from the clipboard) also dropped the castling rights.
- **F4 opens its debug window,** which shows every line sent and received. Start there when it reports a fault.
- **What others say:** that its support for Chess960 came before today's standard and was never changed ([2013](https://talkchess.com/viewtopic.php?t=47481)). One engine's builder reports that writing `O-O` works ([2020](https://talkchess.com/viewtopic.php?t=73132&start=60)), which is not what we saw. Several suggest the adapter Polyglot; we have not tried it.

### Cute Chess

- **Calls Chess960 `fischerandom`** in its list of variants. It works there with Calvin (2026-12-23): in a game David played from a start with the king on g1, both sides castled and all 41 moves were legal by python-chess. Leave `UCI_Chess960` to the program. This is the one to use for Chess960.

## Match runners

### fastchess

- **Accepts only `true` and `false`, in lower case, as the default of an on/off option** (2026-12-21). See Lynx.

## Engines we play against

### Lynx 0.13.0, 0.16.0, 0.19.0 and 1.3.0

- **Announces on/off options with a default of `False` or `True`,** with a capital letter, which fastchess refuses (2026-12-21). *We* start it through a small script that puts just those words into lower case (`results/game-review-tool/job.sh`).
- **Writes a log unless told not to.** *We* turn `EnableLogging` off in its `appsettings.json`.
- **Sends faulty lines of analysis now and then** (0.13.0). fastchess warns about them, and a count of "illegal moves" once took six such warnings for real ones. *We* leave them out of the count: the moves it played were legal.
- **Moves almost at once in short games:** at 30 s + 0.3 it spent about a tenth of a second a move and lost 200 to 0. *We* play other engines at 2 min + 1 s, where their ratings come from.

### Lynx 1.5.0

- **Does not always start when 30 copies start at once** (2026-12-25). Alone it answers. In a match some copies never sent `uciok`, neither in ten seconds nor in two minutes, and fastchess stopped the match. 1.3.0 and 1.7.0 started normally in the same job. The cause is not known. *We* no longer play it. *Proof:* `results/game-review-calvin-0.6.0-2026-12-25/`.

### Blunder 8.0.0

- **Takes seconds to start,** because it builds its tables first. A check that sent `isready` and `quit` at once wrongly failed it. *We* send `uci` and wait patiently, then `isready`.

### MinimalChess 0.4.1 and 0.5

- **Never start on Ubuntu 24.04:** they need an older libssl than it has. *We* do not use them.

## Lichess

### lichess-bot

- **Takes 10 seconds over its first move, whatever the engine does.** Two early games were abandoned by the opponent, and this was the suspect. *We* cut it to 2 seconds with a change to our copy, which an update would undo.
- **Challenges that wait while it is playing are usually withdrawn** before it can accept them. *We* let it play two games at once, one place kept for people.

More about running the bot, and about rented servers, is in [`operations.md`](operations.md), items 14 and 16.
