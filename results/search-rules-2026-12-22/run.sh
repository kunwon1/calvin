#!/bin/sh
# SPDX-FileCopyrightText: 2026 David Moore
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Builds the search at commit cc03236 with each patch here, and plays the
# seven matches of step A6. Run it from the top of a clean checkout, on a
# computer that does nothing else. Needs fastchess, as Levy does.
set -eu
here=results/search-rules-2026-12-22
builds=target/search-rules
work=target/search-rules-source
mkdir -p "$builds"
cargo build --release --locked -p levy
if [ ! -e "$builds/complete" ]; then
    [ -e "$work" ] || git worktree add --detach "$work" cc03236
    for patch in main "$here"/*.patch; do
        name=$(basename "$patch" .patch)
        git -C "$work" checkout -q -- crates
        [ "$name" = main ] || git -C "$work" apply "$PWD/$patch"
        (cd "$work" && CARGO_TARGET_DIR=target cargo build --release --locked -p calvin)
        cp "$work/target/release/calvin.exe" "$builds/$name.exe" 2>/dev/null ||
            cp "$work/target/release/calvin" "$builds/$name.exe"
    done
    git worktree remove --force "$work"
    touch "$builds/complete"
fi
play() { # name, new, old, what is asked
    [ -e "results/rule-$1.txt" ] && return
    target/release/levy match --name "rule-$1" --new "$builds/$2.exe" --old "$builds/$3.exe" \
        --elo0 0 --elo1 10 --about "step A6: $4, commit cc03236 and $here"
}
play null-move main no-null-move "with null move against without"
play late-reductions main no-late-reductions "with late move reductions against without"
play killers-history main no-killers-history "with killer moves and history against without"
play check-extension main no-check-extension "with the check extension against without"
play principal-variation main no-principal-variation "with principal variation search against without"
play root-principal-variation root-principal-variation main "with principal variation search at the root against without"
play aspiration-windows aspiration-windows main "with aspiration windows against without"
