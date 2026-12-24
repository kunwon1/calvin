#!/bin/bash
# SPDX-FileCopyrightText: 2026 David Moore
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Runs on the rented server: the learning round after kira-18.
#   1. kira-18 plays eight new sets of games, about 215 million positions.
#   2. Two networks learn from all of them: new-128, as wide as kira-18, and
#      new-256, twice as wide.
#   3. Each plays kira-18 on the clock; if both pass, they play each other.
# `prepare.sh` makes the folder it runs in:
#   source.tar.gz   the source, with kira-18 built in
#   settings        bench= (what the engine must count), sets= (their seeds),
#                   games= (in each set), epochs=, clock= (most games in a
#                   match); for a trial at home also fastchess= (the program,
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
mkdir -p "$out" src wide bin data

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
    sed -i 's/^pub const HIDDEN: usize = 128;/pub const HIDDEN: usize = 256;/' wide/crates/kira-net/src/network.rs
    grep -q '^pub const HIDDEN: usize = 256;' wide/crates/kira-net/src/network.rs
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
    compile src -p calvin -p levy -p kira-datagen
    compile wide -p kira-net # And its trainer.
    cp src/target/release/{calvin,levy,kira-datagen}$exe bin
    cp src/target-v3/release/kira-train$exe "bin/kira-train-128$exe"
    cp wide/target-v3/release/kira-train$exe "bin/kira-train-256$exe"
    cp "bin/calvin$exe" "bin/kira-18$exe"
    counted=$("bin/calvin$exe" bench < /dev/null | awk '{ print $1 }')
    [ "$counted" = "$(setting bench)" ] || { log "bench $counted is not right"; return 1; }
}

# Builds the engine with a network inside. Each has a folder of its own: in a
# shared one, Cargo once took the engine before it for this one.
engine_with() {
    local name=$1 from=src
    [ "${name#*-}" = 256 ] && from=wide
    mkdir -p "src-$name"
    tar xzf source.tar.gz -C "src-$name"
    cp $from/crates/kira-net/src/network.rs "src-$name/crates/kira-net/src/network.rs"
    cp "$out/$name.kira" "src-$name/networks/kira-18.kira"
    (cd "src-$name" && CARGO_TARGET_DIR=target cargo build --quiet --release --locked -p calvin < /dev/null)
    cp "src-$name/target/release/calvin$exe" "bin/$name$exe"
}

# An engine plays with its own network if it thinks the same when told to load
# that network, and otherwise than kira-18.
check_engine() {
    local name=$1 inside
    inside=$(think "bin/$name$exe" "")
    if [ -z "$inside" ] || [ "$inside" != "$(think "bin/$name$exe" "$out/$name.kira")" ] ||
        [ "$inside" = "$(think "bin/kira-18$exe" "")" ]; then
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
        --at-once "$at_once" --tc "$tc" --about "the round after kira-18: $2 against $3; $where"
}

make_games() {
    local seed
    for seed in $(setting sets); do
        log "$seed: $("bin/kira-datagen$exe" --network src/networks/kira-18.kira --threads "$threads" \
            --seed "$seed" --games "$games" --nodes 2000 --out "data/$seed.data" < /dev/null)" | tee -a "$out/games.txt"
        echo "$seed.data $(git hash-object --no-filters "data/$seed.data")" >> "$out/games.txt"
    done
}

learn() {
    local name files
    files=$(setting sets | sed 's#[^ ]*#data/&.data#g; s/ /,/g')
    for name in new-128 new-256; do
        log "training $name"
        "bin/kira-train-${name#*-}$exe" --data "$files" --seed 1 --epochs "$epochs" --rate 0.001 \
            --score-share 0.5 --fade 0.998 --out "$out/$name.kira" > "$out/training-$name.txt"
        tail -n 2 "$out/training-$name.txt"
        engine_with "$name"
        check_engine "$name"
        pack unfinished
    done
}

# The Elo a match estimated, or nothing.
elo() { sed -n 's/^ *Elo: \([^ ]*\) .*/\1/p' "$out/$1.txt" 2> /dev/null | head -n 1 || true; }

strength() {
    local name best
    for name in new-256 new-128; do
        on_the_clock "clock-$name" "$name" kira-18
    done
    # Those that passed, the largest gain first.
    mapfile -t best < <(for name in new-256 new-128; do
        if grep -q '^decision: passed' "$out/clock-$name.txt" 2> /dev/null; then echo "$(elo "clock-$name") $name"; fi
    done | sort -rn | awk '{ print $2 }')
    log "passed against kira-18, best first: ${best[*]:-none}" | tee -a "$out/summary.txt"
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
stage strength
log "all done"
exit "$failed"
