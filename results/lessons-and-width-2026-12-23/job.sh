#!/bin/bash
# SPDX-FileCopyrightText: 2026 David Moore
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Runs on the rented server: the first round of steps D5 and E1. Two kinds of
# lessons, each in a network of 64 and of 128 hidden numbers:
#   old-64    kira-17 itself, half search score, fade 0.998 (not trained again)
#   new-64    a quarter search score, no fade
#   old-128   as old-64, twice as wide
#   new-128   as new-64, twice as wide
# All learn from the same four sets of games as kira-17, made again here; their
# fingerprints must be the same.
#   1. The new lessons play the old at each width, at a fixed number of
#      positions a move: which lessons teach more?
#   2. Each new network plays kira-17 on the clock: which makes Calvin stronger?
#   3. The best two of those play each other on the clock.
# `prepare.sh` makes the folder it runs in:
#   source.tar.gz   the source of everything but the player of the games
#   player.tar.gz   the source as it was when kira-17's games were made. The
#                   search plays them, and has had new piece values since
#   settings        games= (in each of the four sets), epochs=, clock= (most
#                   games in a match on the clock), fixed= (games of the
#                   others); for a trial at home also fastchess= (the program,
#                   so that nothing is installed), at-once=, tc=, threads= and
#                   seconds=
#
# Results are stored after every part, not only at the end. Nothing is started
# or carried on past the server's deadline, less a margin.
#
# Downloads, as for the earlier jobs: build tools from Ubuntu, Rust through
# rustup, fastchess 1.8.3 checked against its published fingerprint.
set -euo pipefail
cd "$(dirname "$0")"
job=$(pwd)
out=$job/results
margin=900 # Seconds before the deadline by which all is stored.
mkdir -p "$out" src wide player bin data
plain_bench=1567227
player_bench=1415176

log() { echo "[$(date -u +%H:%M:%S)] $*"; }
setting() { sed -n "s/^$1=//p" settings; }
left() { echo $((stop - $(date +%s))); }

# Stores what there is so far under this server's name. The exit code goes in
# too, so that a pack fetched before the last one is still complete.
pack() {
    [ -n "$trial" ] && return 0
    echo "$1" > code-so-far
    tar czf /tmp/so-far.tar.gz --ignore-failed-read \
        --transform 's/^code-so-far$/exit-code/' results job.log code-so-far &&
        curl --fail --silent --show-error --retry 5 --upload-file /tmp/so-far.tar.gz \
            "$(sudo cat /etc/calvin/results-link)" > /dev/null &&
        log "results so far are stored" || log "WARNING: could not store the results so far"
}

stage() {
    local started
    started=$(date +%s)
    echo "$1" > stage
    log "stage $1: start"
    "$1"
    echo "$1 $(($(date +%s) - started))" >> "$out/timings.txt"
    log "stage $1: done in $(($(date +%s) - started))s"
    pack unfinished
}

setup() {
    tar xzf source.tar.gz -C src
    tar xzf source.tar.gz -C wide
    tar xzf player.tar.gz -C player
    sed -i 's/^pub const HIDDEN: usize = 64;/pub const HIDDEN: usize = 128;/' wide/crates/kira-net/src/network.rs
    grep -q '^pub const HIDDEN: usize = 128;' wide/crates/kira-net/src/network.rs
    [ -n "$trial" ] && { cp "$trial" "bin/fastchess$exe"; return; }
    local apt=(sudo DEBIAN_FRONTEND=noninteractive apt-get -o DPkg::Lock::Timeout=900 -qq)
    "${apt[@]}" update
    "${apt[@]}" install -y build-essential git > /dev/null
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs |
        sh -s -- -y --profile minimal --default-toolchain none > /dev/null
    curl -fsSL -o fastchess.tar \
        https://github.com/Disservin/fastchess/releases/download/v1.8.3-alpha/fastchess-linux-x86-64.tar
    echo "7ab4879eda78de88f210d87c04c65f9ea274d20e18d4f1745c6a3ddd8ef35d7e  fastchess.tar" |
        sha256sum --check --quiet
    mkdir -p fastchess-files
    tar xf fastchess.tar -C fastchess-files
    find fastchess-files -type f -name fastchess -exec cp {} bin/fastchess \;
    chmod +x bin/fastchess
    lscpu > "$out/lscpu.txt"
}

# Builds in a folder of source: the trainer for AVX2, everything else plain.
compile() {
    (
        cd "$1"
        shift
        CARGO_TARGET_DIR=target cargo build --quiet --release --locked "$@" < /dev/null
        RUSTFLAGS="-C target-cpu=x86-64-v3" CARGO_TARGET_DIR=target-v3 \
            cargo build --quiet --release --locked -p kira-train < /dev/null
    )
}

build() {
    local counted
    # shellcheck source=/dev/null
    [ -n "$trial" ] || . "$HOME/.cargo/env"
    compile src -p calvin -p levy
    compile wide -p kira-net # And its trainer.
    (cd player && CARGO_TARGET_DIR=target cargo build --quiet --release --locked -p calvin -p kira-datagen < /dev/null)
    cp src/target/release/{calvin,levy}$exe bin
    cp player/target/release/kira-datagen$exe bin
    cp src/target-v3/release/kira-train$exe "bin/kira-train-64$exe"
    cp wide/target-v3/release/kira-train$exe "bin/kira-train-128$exe"
    cp src/networks/kira-17.kira "$out/old-64.kira"
    cp "bin/calvin$exe" "bin/old-64$exe"
    counted=$("bin/calvin$exe" bench < /dev/null | awk '{ print $1 }')
    [ "$counted" = "$plain_bench" ] || { log "bench $counted is not right"; return 1; }
    counted=$("player/target/release/calvin$exe" bench < /dev/null | awk '{ print $1 }')
    [ "$counted" = "$player_bench" ] || { log "bench $counted of the player is not right"; return 1; }
}

# Builds the engine with a network inside. Each has a folder of its own: in a
# shared one, Cargo once took the engine before it for this one.
engine_with() {
    local name=$1 from=src
    [ "${name#*-}" = 128 ] && from=wide
    mkdir -p "src-$name"
    tar xzf source.tar.gz -C "src-$name"
    cp $from/crates/kira-net/src/network.rs "src-$name/crates/kira-net/src/network.rs"
    cp "$out/$name.kira" "src-$name/networks/kira-17.kira"
    (cd "src-$name" && CARGO_TARGET_DIR=target cargo build --quiet --release --locked -p calvin < /dev/null)
    cp "src-$name/target/release/calvin$exe" "bin/$name$exe"
}

# An engine plays with its own network if another of the same width, told to
# load that network, thinks the same, and thinks otherwise when not told.
check_engine() {
    local name=$1 other=$2 inside loaded
    inside=$(think "bin/$name$exe" "")
    loaded=$(think "bin/$other$exe" "$out/$name.kira")
    if [ -z "$inside" ] || [ "$inside" != "$loaded" ] || [ "$inside" = "$(think "bin/$other$exe" "")" ]; then
        log "$name does not play with its network"
        return 1
    fi
    log "$name plays with its network; $("bin/$name$exe" bench < /dev/null)" | tee -a "$out/summary.txt"
}

# What an engine thinks of a position, without the times.
think() {
    { printf 'setoption name EvalFile value %s\nposition startpos moves e2e4 c7c5\ngo nodes 20000\n' "$2"
      sleep 2
      echo quit; } | "$1" | tr -d '\r' | sed -n 's/ nps .* pv / pv /p'
}

# Runs Levy. Whatever goes wrong in a match, the job goes on.
levy() {
    local task=$1 name=$2 code=0 record
    shift 2
    if [ "$(left)" -lt 60 ]; then
        echo "$name: not played, no time left" | tee -a "$out/summary.txt"
        return
    fi
    log "$name: start, at most $(($(left) / 60)) minutes"
    record=src/target/levy/$name.pgn
    (
        cd src
        FASTCHESS=$job/bin/fastchess$exe exec timeout --signal=TERM --kill-after=60 "$(left)" \
            "$job/bin/levy$exe" "$task" --name "$name" "$@"
    ) > "$out/$name.log" 2>&1 < /dev/null || code=$?
    if [ "$code" = 0 ]; then
        cp "src/results/$name.txt" "$out"
        echo "$name: $(head -n 2 "$out/$name.txt" | tr -s '\n ' ' ')" | tee -a "$out/summary.txt"
    elif [ "$code" = 124 ] || [ "$code" = 137 ]; then
        echo "$name: stopped, out of time: undecided" | tee -a "$out/summary.txt"
    else
        failed=1
        echo "$name: FAILED with code $code: $(tail -n 1 "$out/$name.log")" | tee -a "$out/summary.txt"
    fi
    if [ -f "$record" ]; then gzip -c "$record" > "$out/$name.pgn.gz"; fi
    pack unfinished
}

# A match on the clock between two engines, with bounds [0, 5].
on_the_clock() {
    levy match "$1" --new "$job/bin/$2$exe" --old "$job/bin/$3$exe" --games "$clock" --elo0 0 --elo1 5 \
        --at-once "$at_once" --tc "$tc" --about "steps D5 and E1: $2 against $3; $where"
}

# Set 21 was played by kira-15, the others by kira-16.
make_games() {
    local seed player made
    while read -r seed player known; do
        log "$seed by $player: $("bin/kira-datagen$exe" --network "src/networks/$player.kira" --threads "$threads" \
            --seed "$seed" --games "$games" --nodes 2000 --out "data/$seed.data" < /dev/null)" | tee -a "$out/games.txt"
        made=$(git hash-object --no-filters "data/$seed.data")
        echo "$seed.data $made" >> "$out/games.txt"
        if [ -z "$trial" ] && [ "$made" != "$known" ]; then
            log "set $seed is not the one kira-17 learned from"
            return 1
        fi
    done << 'END'
21 kira-15 5d77242cdb6589591cf17f46abfc1efb457cbd16
22 kira-16 ba7dda75d0573e85c4033757e512a9c4d1256481
23 kira-16 8104cd154659362f5571e0684492e309d41abc5f
24 kira-16 9eacf0755474d4373b4ab528376147a7c58e2ec1
END
}

learn() {
    local name lessons
    for name in new-64 new-128 old-128; do
        lessons=(--score-share 0.5 --fade 0.998)
        [ "${name%-*}" = new ] && lessons=(--score-share 0.25 --fade 1)
        log "training $name"
        "bin/kira-train-${name#*-}$exe" --data data/21.data,data/22.data,data/23.data,data/24.data --seed 1 \
            --epochs "$epochs" --rate 0.001 "${lessons[@]}" --out "$out/$name.kira" > "$out/training-$name.txt"
        tail -n 2 "$out/training-$name.txt"
        engine_with "$name"
        pack unfinished
    done
    check_engine new-64 old-64
    check_engine new-128 old-128
    check_engine old-128 new-128
}

lessons() {
    local width
    for width in 64 128; do
        levy networks "fixed-lessons-$width" --engine "$job/bin/old-$width$exe" --new "$out/new-$width.kira" \
            --old "$out/old-$width.kira" --games "$fixed" --at-once "$((at_once + 1))" \
            --about "step D5: a quarter search score and no fade, against half and 0.998, $width hidden numbers"
    done
}

# The Elo a match estimated, or nothing.
elo() { sed -n 's/^Elo: \([^ ]*\) .*/\1/p' "$out/$1.txt" 2> /dev/null | head -n 1 || true; }

strength() {
    local name best
    for name in new-64 new-128 old-128; do
        on_the_clock "clock-$name" "$name" old-64
    done
    # Those that passed, the largest gain first.
    mapfile -t best < <(for name in new-64 new-128 old-128; do
        if grep -q '^decision: passed' "$out/clock-$name.txt" 2> /dev/null; then echo "$(elo "clock-$name") $name"; fi
    done | sort -rn | awk '{ print $2 }')
    log "passed against kira-17, best first: ${best[*]:-none}" | tee -a "$out/summary.txt"
    if [ "${#best[@]}" -ge 2 ]; then
        on_the_clock clock-final "${best[0]}" "${best[1]}"
    fi
}

trial=$(setting fastchess)
trap 'pack $?' EXIT
exe=
if [ "${OS:-}" = Windows_NT ]; then
    exe=.exe
    job=$(cygpath -m "$job")
    out=$job/results
fi
games=$(setting games)
epochs=$(setting epochs)
clock=$(setting clock)
fixed=$(setting fixed)
tc=$(setting tc)
tc=${tc:-8+0.08}
threads=$(setting threads)
threads=${threads:-$(nproc)}
at_once=$(setting at-once)
at_once=${at_once:-$(($(nproc) - 2))}
failed=0
if [ -n "$trial" ]; then
    where="a trial"
    stop=$(($(date +%s) + $(setting seconds)))
else
    where="a rented OVH C3-64, nothing else running"
    deadline=$(sudo sed -n 's/^CALVIN_DEADLINE=//p' /etc/calvin/reaper.env)
    [ -n "$deadline" ] || { log "no deadline found"; exit 1; }
    stop=$((deadline - margin))
fi
log "$at_once games at once on $(nproc) processors, until $(date -u -d "@$stop" +%H:%M:%S)"
stage setup
stage build
stage make_games
stage learn
stage lessons
stage strength
log "all done"
exit "$failed"
