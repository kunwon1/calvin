# Where Calvin's judgement is flat, 2026-12-23

kira-17 made Calvin much stronger and halved its blunders, but still underrates large advantages (see `results/missed-attack-2026-12-23/`). David passed on an outside suggestion to break the error down by kind of position, and to ask whether more data will cure it or the training or the network must change.

**Finding: more data alone probably will not. The lessons are too flat, and the network falls short even of them. Kings under attack are not a special blind spot.**

## By kind of position

26,000 positions from the reviews of 0.4.0 and 0.5.0 where Stockfish 19 (250,000 positions) says between 0.5 and 10, drawn at random; each program then looked at 10,000 positions for each. Medians for the better side, in centipawns, where Stockfish says +3 to +5 (its median is about +4):

| Kind | n | kira-15 | kira-17 | kira-17 under +1 |
|---|---|---|---|---|
| Both queens | 2,027 | 126 | 141 | 28% |
| - kings on opposite wings | 352 | 132 | 144 | 26% |
| - worse king exposed | 720 | 134 | 153 | 24% |
| - worse king sheltered | 1,307 | 123 | 135 | 30% |
| One side has a queen | 67 | 192 | 186 | 16% |
| No queens | 377 | 169 | 182 | 10% |
| Endgame | 2,087 | 219 | 227 | 6% |

All bands are in `table.txt`. "Exposed" means at most one own pawn on the king's three files, one or two ranks in front of it.

- Large advantages are compressed everywhere, most with both queens on.
- kira-17 learned from nearly six times the positions of kira-15, and moved from 126 to 141.
- The missed attack is an ordinary case of it.

## What training teaches

700 games made as training games are (kira-16, 2,000 positions a move, seed 990017). Stockfish (40,000 positions) judged a random sample of 3,400 of their positions. Where it says +3 to +5 with both queens on, 237 positions, as Calvin's centipawns:

| | |
|---|---|
| What the results support (69% won) | 276 |
| The old network's search score | 165 |
| **What the formula teaches now** (half score, half result, fade 0.998) | **194** |
| the same without the fade | 218 |
| a quarter score, fade 0.998 | 210 |
| a quarter score, no fade | 246 |
| **What kira-17 says at a glance** | **140** |

- **The lessons are flat for two reasons of about equal size:** half of each is the score of an older network that was flat already, and the result is faded.
- **kira-17 says less than it is taught,** by 30 to 82 (95%). Too little room is the likely reason: 64 hidden numbers, and inputs that ignore where the king stands. This does not prove it.
- **There is no lack of such positions:** 42% of the sample's positions have both queens on.

## Limits

- The two scales differ. Stockfish's +4 is not worth +4 in games at 2,000 positions a move, so kinds of position are to be compared with each other, not with Stockfish's number.
- Positions of one game resemble each other, and the training sample is small. Its ranges are drawn from positions, not from games, so they are a little too narrow.
- The positions come from Calvin's games against weaker engines.
- A steeper score is not a stronger engine. Multiplying every score would mend the table and no move. Matches decide.

Stockfish only judged (decision 45). None of this goes into training or tuning.

## To measure another network

    python breakdown.py judge ENGINE NAME judged.jsonl.gz new.jsonl.gz
    python breakdown.py table new.jsonl.gz 0.4.0 0.5.1 NAME
    python breakdown.py taught ENGINE training-sample.jsonl.gz

`0.4.0` holds kira-15 and `0.5.1` kira-17. `table.txt` and `taught.txt` are what the last two print for them.
