# Each search rule on its own

Step A6 of the plan ([issue 8](https://github.com/kunwon1/calvin/issues/8), part 2). Each patch here changes one rule of the search at commit `cc03236` and nothing else. `run.sh` builds the versions and plays the seven matches through Levy, one after another, at 8 s + 0.08 with bounds [0, 10]. It asks each time whether the version **with** the rule gains.

| Rule | Patch | With the rule | Without it | `bench`, patched |
|---|---|---|---|---|
| Principal variation search | `no-principal-variation` | as it is | patched | 4,617,190 |
| Killer moves and history | `no-killers-history` | as it is | patched | 5,021,825 |
| Null move | `no-null-move` | as it is | patched | 8,352,700 |
| Late move reductions | `no-late-reductions` | as it is | patched | 11,819,513 |
| Check extension | `no-check-extension` | as it is | patched | 2,482,654 |
| Principal variation search at the root | `root-principal-variation` | patched | as it is | 4,401,644 |
| Aspiration windows | `aspiration-windows` | patched | as it is | 4,089,031 |

Unpatched, `bench` is 4,187,446.

- **The tests of the search pass** on every version, but for the two that ask null-move pruning to act. The patch without the check extension also takes it out of the test's own reference.
- **Without principal variation search**, moves late in the order are still tried at less depth first, but with the full window.
- **The aspiration windows are written anew**, because the code tried on 2026-12-21 was not kept. They start 40 units of the network either side of the last score, from depth 5, and grow fourfold on the side that failed. These numbers are our own guesses, so a rejection would speak only against this form.
- **Run nothing else meanwhile**, the Lichess bot included. The script skips matches that already have a result, so it can be stopped between matches and started again; a match stopped halfway starts over.
