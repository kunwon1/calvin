# Decision log

Every decision, numbered, in the order it was taken. A decision that replaces an earlier one says so; the earlier one stays in the list. The plan is in [`PLAN.md`](../PLAN.md).

Until 2026-12-21 this was section 13 of `PLAN.md`.

All decided 2026-12-19.

1. Language: Rust.
2. Approach: alpha-beta search with NNUE evaluation, written from scratch.
3. Names: Calvin (engine), Kira (evaluation), Levy (testing harness), Milton (tablebases), Scruffles (reserved).
4. Training data: self-generated only. No external datasets, networks or tables.
5. Sourcing: no external chess code or data; ideas from published descriptions only. General tooling, a match runner, other engines as opponents, published move counts and the UCI specification are allowed.
6. Clean room is an internal standard, not a public claim.
7. Syzygy tablebases excluded as external data (for testing only, see decision 62).
8. Kira's trainer: our own, no framework; CPU reference first, then CUDA.
9. Zero knowledge: no hand-written evaluation; rules built in; piece values used by the search are learned too.
10. Major milestone 1: completes a game in real chess software (Cute Chess and Arena).
11. Major milestone 2: a single win against David, rated 1385.
12. Build order: training pipeline before playing strength.
13. Rust standards: exemplar-grade, safe, stable-only.
14. Deviations only with no alternative; each registered in `DEVIATIONS.md` and at the code site.
15. `unsafe` pre-approved in four places: array lookups, shared transposition table, vector inference, GPU binding.
16. In the first three, a measured speed loss qualifies, and "measured" means passing an SPRT match against the safe version.
17. GPU binding quarantined in `kira-cuda`; additional GPL permission for NVIDIA's libraries, scoped to that crate.
18. Testing first-class: tests with every change, coverage gate, hooks, CI enforcement.
19. Community trust is a top priority; all trust practices in section 9 adopted.
20. AI assistance stated at the top of the README.
21. Match runner: fastchess, driven by Levy. Levy never referees.
22. Repository: `calvin`, public, David's personal github.com account, copyright David Moore, GPL-3.0-or-later.
23. This machine as a self-hosted CI runner, own commits only, with safeguards.
24. CUDA Toolkit 12.9 with driver branch 580.
25. Defaults: coverage floors start at 95% and 90%; overflow checks on in shipped builds until measured; develop on Windows with Linux and macOS in CI; AI co-author line on commits.
26. Cloud compute (decided 2026-12-20, was undecided): OVH Public Cloud through OVH's official `ovhcloud` program, project calvin-dev, C3-64 servers by default, a $50-a-month spending alert, no server living over 12 hours. Details in section 12.3.
27. README opening wording approved (section 9.1).
28. Test harness uses standard published opening sets. Training data still starts only from our own generated positions.
29. Precedence: when community trust conflicts with the sourcing rules, trust wins.

Decided 2026-12-19, during build step 1:

30. Commits to this repository use David's private GitHub email address, set in the repository's own git configuration.
31. Windows builds use Microsoft's compiler tools (the Visual Studio Build Tools), which the CUDA toolkit will need later anyway.

Decided 2026-12-20:

32. Test matches start from the published opening set `8moves_v3` (34,700 balanced openings of eight moves, CC0). It is kept in the repository under `openings/`.
33. After the repetition fault, learning started again from random numbers. Decided by David.
34. Kira keeps 64 hidden numbers, and learning rounds make several times as many training games as before, on rented servers. Decided by David 2026-12-21, on the evidence in `results/data-and-size-2026-12-21.txt`.
35. The bigger learning rounds continue from kira-9 (round 11 on), ten rounds to a server job, after two preparations: training is made repeatable on any machine, and a single-round test picks the number of games a round. Decided by David 2026-12-21.
36. Learning rounds make 64,000 games each, the largest size tested, whose gain had not levelled off. Decided by David 2026-12-21, on the evidence in `results/round-size-2026-12-21.txt`.
37. Releases on GitHub at significant milestones, as practice from now on, the first when learning rounds 11 to 20 are done and measured: a version tag, ready-built programs, and release notes with measured results and their error bars (principle 5). Each release's notes and files are shown to David before publishing. Decided by David 2026-12-21. How (David, 2026-12-21): versions follow semantic versioning (MAJOR.MINOR.PATCH), managed by Claude as the project goes; the programs are built by a GitHub workflow, as GitHub's own machines are free for public repositories; the first release adds a short section to the README, and the README gets a full review and update with it; the Lichess bot moves to each release, and its greeting names the version.

Decided by David 2026-12-21, at the decision point after the first night of search tests and the first 63 Lichess games (evidence: `target/exp/DECISION-POINT-2026-12-21.md` and `REPORT-2026-12-21.md`, local; the numbers that matter are repeated here). Each one says what it rests on and how to undo it.

38. **The forced-checkmate test is split in two.** With late move reductions switched off, a search N plies deep must still find every mate in N (the strict test of the core search). With them on, each mate must be found within a fixed bound of extra plies. *Basis:* reductions look at late moves less deeply on purpose, so the strict promise no longer holds for the full search; this is the standard technique, and the strict test still guards the core. *Undo:* if reductions are removed, merge the two tests back into the strict one.
39. **The plain-search comparison test gives its reference search the same check extension** (one more ply when in check), so both must still agree exactly. *Basis:* alpha-beta is proven to give the same score as a full search of the same tree (Knuth and Moore, 1975, from memory); the extension changes the tree, and a reference that extends the same way searches the same tree. *Undo:* if the extension goes, drop it from the reference too.
40. **Order of work: the search before more learning rounds.** Commit the measured search steps (principal variation search, killer moves and history, null move, late move reductions, check extension), each with its tests; release 0.3.0 and move the Lichess bot to it; then new learning rounds, with the new search making the training games. *Basis:* our own measurements, not theory: the steps measured about +300 Elo at 8 s + 0.08 (+315 ± 61 through reductions, +22 ± 15 for the extension), while rounds 15 to 20 gave +20 to +40 or failed. That deeper training games will restart Kira's progress is a hypothesis to test. *Undo:* each step is its own commit and can be reverted alone; a step's commit message carries its match result.
41. **The two-limit time management is committed with the search,** described as safe, not as a gain. *Basis:* a soft limit (start no new depth) and a hard limit (stop now) is the standard design; measured +5.0 ± 6.9 at 10 + 0.1 (6,000 games) and +4.0 ± 15.2 at 60 + 0.6 (1,200 games), no game lost on time. *Undo:* revert its commit.
42. **An outside yardstick.** A short local match series against two or three open-source engines rated near Calvin's level, before and after 0.3.0, so that gains are not measured only against Calvin itself. Allowed as opponents by decision 5; Claude proposes the engines, and David approves each download, which is logged in `PROVENANCE.md`. *Basis:* the rating lists' practice; gains against an engine's own earlier versions tend to overstate gains against others, and on Lichess 0.2.0 has not yet shown the +259 ± 41 its network measured against kira-9. *Undo:* drop the series; nothing in the engine depends on it.
43. **Challenges that arrive while both bot slots are busy are left as they are.** Lichess's reason for every refused accept so far was "The challenge has been canceled": the challenger gave up waiting. *Basis:* judgment; it costs nothing. *Undo:* decline at once while busy, a lichess-bot setting or patch.
44. **Close analysis of a Lichess game uses Lichess's own "Request a computer analysis" button,** clicked by David; Claude reads the result. No outside engine is installed for analysis. *Basis:* our sourcing rule (decision 5 allows outside engines only as opponents), not chess theory; the API cannot request an analysis. *Undo:* a new decision allowing one engine for analysis only, never for training.
45. **Stockfish may analyse Calvin's games, and nothing else** (decided by David 2026-12-21, replacing decision 44's "no outside engine is installed for analysis"; Lichess's own analysis stays available). One outside engine, Stockfish 19 (GPL-3.0, from its official releases, kept outside the repository and logged in `PROVENANCE.md`), judges the moves of Calvin's games, to find and classify its mistakes and the areas they point to. Its evaluations never become training data, never go into the engine, and are never used to tune anything directly; a fix it points to must still be learned or come from search (principle 1). *Basis:* David's wish to review all of 0.3.0's games before making changes; standard practice among engine authors; the limits keep principles 1 and 2 intact. *Undo:* back to decision 44.
46. **The next learning rounds test two lineages side by side** (decided by David 2026-12-21, refining the training step of decision 40). Once the new search generates the training games: lineage A continues from kira-15 as before; lineage B starts again from random numbers, with the new search from its first round. Both are measured against the outside engines (decision 42) as well as against each other, and the stronger becomes the main line. *Background:* each round already trains its network from random weights on the last four rounds' positions (window 4), so what carries over between generations is the games, not the weights; a fresh lineage tests whether games chosen by older, weaker players hold the networks back. *Basis:* our proposal, not established practice; it is cheap (rounds 11 to 20 cost about $0.75) and the search has changed by about 350 Elo. A cheaper middle course, keeping the lineage but re-scoring older positions with the current engine, stays open. *Undo:* continue lineage A alone.

Decided by David 2026-12-21, after the audit of the same day (`reports/2026-12-21/audit.md`). He accepted every recommendation the audit made about the project's restrictions; decision 50 is his own.

47. **The search may use piece values that Calvin has learned.** Replaces the last clause of decision 9 in practice: the values are still never hand-set and never taken from elsewhere, but the search no longer has to do without them. They are read out of Kira or tuned on the results of Calvin's own games, and the code that produces them is in the repository. *Basis:* the audit found the restricted exchange search and the unordered captures to be the search's largest weakness, both forced by having no values; strong engines tune these numbers on their own games too. *Undo:* back to a search that uses no values.
48. **The CUDA port is dropped; a general training framework may be adopted later as tooling.** Replaces the second half of decision 8, and decisions 17 and 24. Our own CPU trainer stays, as the reference and as the only trainer until it is the limit. When it is, a framework such as `bullet` (MIT, written in Rust, used by engines that train from zero knowledge) may train Kira, on Calvin's own games only. No `kira-cuda` crate will be written, so no crate permits `unsafe`, and the fourth pre-approved place of decision 15 lapses. *Basis:* the trainer already handles about 1.2 million positions a second, and the limit on strength is the amount of data, not training speed; a GPU binding of our own would be weeks of work outside Rust's guarantees. *Undo:* write the port.
49. **Third-party crates are allowed in tooling, never in the engine.** `calvin-core`, `calvin-search`, `kira-net` and `calvin` keep to the standard library, and `cargo xtask dependencies` checks it. `xtask`, `levy` and other programs that never ship in the engine may use third-party crates, each checked by `cargo-deny`. *Basis:* the tooling parses JSON by hand to obey the old rule, which is brittle and buys nothing for the engine. *Undo:* remove the crates.
50. **Other engines' source code is still not read.** David's decision, against no recommendation either way: rule 3 of section 5.1 stands.
51. **Milton is parked; Syzygy tablebases are left undecided.** Decision 7 stands until someone takes it up. (Syzygy has since been decided: never in games, decision 62.) *Basis:* tablebases are worth a few Elo, and building our own is a very large detour at Calvin's present strength.

Proposed by Claude in the same audit and written into the plan with David's go-ahead for the plan as a whole. They change how the work is done, not what Calvin may know; any of them can be changed back without touching the engine.

52. **Search and engine changes are gated by matches on the clock, run by Levy.** 8 s + 0.08, one thread, Hash 16; 40 s + 0.4 to confirm a large change; SPRT [0, 10] for gains while Calvin is below about 2800, [0, 5] after, and [-5, 0] for changes that should lose nothing. A fixed number of positions a move stays for comparing networks. *Basis:* the five search steps of 0.3.0 were gated at 10,000 positions a move by matches run by hand; that hides a change's cost in speed, and it is not what engine authors accept for search changes (Chess Programming Wiki, "Engine Testing"; the engine testing guide). *Undo:* gate at fixed positions again.
53. **Order of work: the search's foundations before more learning rounds.** Supersedes the timing in decisions 40 and 46: the two lineages still run, but after the faults in issues 1 to 4 are fixed and the exchange search is whole, because every training game so far was played by a search with those faults. Decision 34 (64 hidden numbers) is reopened: it was measured on a few million positions, where larger networks cannot win, and is to be measured again once a training run has 100 million positions or more. Training data accumulates across rounds from then on. *Undo:* run the lineages now.
54. **Jobs for rented servers may be shell scripts.** Every check stays an `xtask` task; a server job is one script from one template with parameters, not a new script per day. Replaces "no shell scripts" in section 6.7, which fifteen scripts in the repository already broke. *Undo:* port the jobs to Rust.
55. **The cloud tooling is retired, and testing moves to OpenBench** (David, 2026-12-21; the audit had proposed only freezing it). `cargo xtask cloud` keeps what makes a rented server impossible to forget, and loses everything about running jobs once OpenBench runs them; item 18's home-built coordinator and worker are not built. The steps are in issue 6. *Basis:* the cloud tooling is about two fifths the size of the engine after two days; OpenBench is what the community uses and trusts (principle 5). *Undo:* keep the tooling.

Decided by David on 2026-12-22.

56. **Overflow checks stay on in released builds.** Settles the open part of decision 25. *Basis:* step A8 measured 1 to 3% in speed, and no gain of 10 Elo without them (`PERFORMANCE.md`). *Undo:* one line in `Cargo.toml`.
57. **OpenBench runs on a small rented server that is always on** (issue 6). Its price goes to David before it is rented.
58. **One game review, not two, for steps A and B.** It is run after C7 and B5 and compared with the review of 0.3.0. *Basis:* the matches already show that the capture work gains, and what comes next is the same either way. *Cost:* the review cannot tell the effect of the capture work from that of the repairs before it.
59. **C7 comes before the rest of step C,** because both of its rules have already gained alone (A6).
60. **The tests on macOS are optional** (David, 2026-12-22). They run on every push in a workflow of their own, and neither `main` nor a release waits for them. Changes the part of decision 25 on macOS in CI. *Basis:* GitHub had no Mac free for two runs on `main`, which were then marked as failed. *Cost:* a fault that shows only on macOS can reach `main`; no program is released for it. *Undo:* move the job back into `ci.yml` and the required checks.
61. **Release 0.6.0 comes before the tuning (C6)** (David, 2026-12-24). It holds kira-19 and those of C8, C9 and C11 that pass their matches. *Basis:* the network and C8 are already a large gain, and the tuning may take days. *Cost:* the gains of the tuning reach users one release later.
62. **Syzygy tablebases are an outside testing tool, as Stockfish is, and Calvin never uses them in games** (David, 2026-12-26). They check that our own tablebases are right, are kept outside the repository, and are logged in `PROVENANCE.md` when they are first used. Nothing of them goes into the engine, our own tablebases, the training data or tuning. If Calvin plays with tablebases, they are its own (Milton). Changes decision 7 for testing only, and closes the question that decision 51 left open (plan F6). *Basis:* having tablebases of our own is the reason to build them; and an independent, exact answer is the best test they can have. *Undo:* back to decision 7.
