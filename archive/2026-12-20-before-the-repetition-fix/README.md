# The first eight learning rounds

These rounds ran on 2026-12-20 with the code of commit `12d0b96`. They are kept as a record and are not in use.

Two faults spoiled their lessons:

- **Calvin gave away won games by repetition.** A score remembered from the first time a position came up hid that the next time would be a draw. David noticed it in a game of Calvin against itself.
- **All wins counted the same, however far off.** Calvin did not learn to finish games, and drew many with a queen or rook against a bare king. From round 2 on, between 27% and 51% of the positions with a queen or rook against a bare king were taught as draws.

Both are fixed, and learning started again from random numbers. The new rounds are in `networks/` and `results/` at the top of the repository.

In the results here, `engine: commit 12d0b96` names the code they ran on.
