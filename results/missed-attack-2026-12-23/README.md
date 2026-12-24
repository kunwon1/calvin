# A missed attack: 29.Nd4 instead of 29.Qh6+, 2026-12-23

Calvin 0.5.1 (network kira-17) against NichtEliasBot on Lichess, 180+0, drawn: <https://lichess.org/6XwR0Kvy>. David asked why it did not play 29.Qh6+, which another analysis with the same engine gave at depth 11.

    2r1rk2/1p1b1p1p/p2p2p1/q2P4/4n1P1/2P2B1P/1P2NP2/1RQ1R1K1 w - - 0 29

**Finding: the evaluation is at fault, not the clock, the table or the search's shortcuts.** One position proves nothing by itself, but it shows the flatness the reviews of 0.4.0 and 0.5.0 found.

## What was measured

Released program, Windows, 1 thread. Scores are in hundredths of a pawn for White.

| Fresh start, 256 MB | Move | Score |
|---|---|---|
| depths 1 to 10 | Qh6+ | 89 at depth 10 |
| depth 11, stopped partway (0.5 s) | Qh6+ | 86, the other analysis's figure |
| depth 11 | Nd4 | 137 |
| depth 12 | Nd4 | 107 |
| depth 13 (reached in the game, in 1.9 s) | Nd4 | 95, as in the game |
| depths 14 to 17, in 35 s | Nf4 | 80, 80, 82, 67 |

- **Clock:** 35 seconds do not bring Qh6+ back. At depth 14, one run gave Nd4 (64) and another Nf4 (80), as the scores are so close.
- **History and table:** with the game's moves, every depth to 16 is the same to the node. With 16, 64 and 256 MB, depths 8 to 13 are the same.
- **Shortcuts:** in a test copy, late moves at full depth, no passing, no far-ahead rule, and all three off at once: Nd4 or Nf4 replaces Qh6+ at depth 9, 10, 10 and 9.
- **Older network:** 0.4.0 (kira-15) does not keep Qh6+ either (Nd4, Ra1, Qf4), so it is not new.

## What Calvin does not see

Stockfish 19, 8 seconds a move: Bxe4 +326, Qh6+ +299, Nd4 +116, Nf4 +26. The plan is Qh6+, Bxe4 and Ng3-e4, with queen and knight against the king.

After 29.Qh6+ Kg8 30.Bxe4 Rxe4 31.Ng3 Rxe1+ 32.Rxe1, with equal material, Calvin says 86 at depth 17 and Stockfish 329:

    2r3k1/1p1b1p1p/p2p2pQ/q2P4/6P1/2P3NP/1P3P2/4R1K1 b - - 0 32

Further down Stockfish's line, a pawn up with the knight on d6, it is 110 to 186 against 413 to 515. The two scales are not the same, but Nd4 comes out about right (95 to 137 against 116), and the attack far too low.

Stockfish only judged (decision 45). Nothing of this goes into training or tuning.
