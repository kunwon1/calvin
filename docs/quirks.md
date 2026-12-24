# Quirks of other programs

Where a program that Calvin works with behaves in a way we did not expect, what it broke, and what we do about it. Begun on 2026-12-23 at David's request. Look here before a new match, and when another program reports a fault that Calvin does not see.

Add an entry when one is found: what was seen and in which version, what we do, and where the proof is. Say so if the cause is a guess.

## Chess programs

### Arena 3.5.1

- **Sends castling as `O-O` and `O-O-O` in Chess960** (2026-12-23). It understands `f8c8`, the king taking its rook, when an engine plays it, but then lists it as `O-O-O` among the moves after `position`. UCI has no such move. Calvin ignored the whole line, answered for the position before it, and Arena ended the game with "Illegal move!". *We* read `O-O`, `O-O-O` and the same with zeros. *Proof:* Arena's own debug log, sent by David; a test in `crates/calvin/src/engine.rs` plays such a line.
- **Does not seem to set `UCI_Chess960`** (2026-12-23). The option had to be ticked by hand, and its name is not found in Arena's program file, where the other UCI options are. *We* write castling from unusual squares the Chess960 way even when the option is off.
- **F4 opens its debug window,** which shows every line sent and received. Start there when it reports a fault.

## Match runners

### fastchess

- **Accepts only `true` and `false`, in lower case, as the default of an on/off option** (2026-12-21). See Lynx.

## Engines we play against

### Lynx 0.13.0, 0.16.0, 0.19.0 and 1.3.0

- **Announces on/off options with a default of `False` or `True`,** with a capital letter, which fastchess refuses (2026-12-21). *We* start it through a small script that puts just those words into lower case (`results/game-review-tool/job.sh`).
- **Writes a log unless told not to.** *We* turn `EnableLogging` off in its `appsettings.json`.
- **Sends faulty lines of analysis now and then** (0.13.0). fastchess warns about them, and a count of "illegal moves" once took six such warnings for real ones. *We* leave them out of the count: the moves it played were legal.
- **Moves almost at once in short games:** at 30 s + 0.3 it spent about a tenth of a second a move and lost 200 to 0. *We* play other engines at 2 min + 1 s, where their ratings come from.

### Blunder 8.0.0

- **Takes seconds to start,** because it builds its tables first. A check that sent `isready` and `quit` at once wrongly failed it. *We* send `uci` and wait patiently, then `isready`.

### MinimalChess 0.4.1 and 0.5

- **Never start on Ubuntu 24.04:** they need an older libssl than it has. *We* do not use them.

## Lichess

### lichess-bot

- **Takes 10 seconds over its first move, whatever the engine does.** Two early games were abandoned by the opponent, and this was the suspect. *We* cut it to 2 seconds with a change to our copy, which an update would undo.
- **Challenges that wait while it is playing are usually withdrawn** before it can accept them. *We* let it play two games at once, one place kept for people.

More about running the bot, and about rented servers, is in [`operations.md`](operations.md), items 14 and 16.
