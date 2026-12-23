#!/bin/bash
# SPDX-FileCopyrightText: 2026 David Moore
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Runs on the rented server: step D3, training on 100 million positions.
#   1. The network from the small test (candidate.kira) plays kira-15 on the
#      clock. The winner is the "teacher", and plays the new training games.
#   2. Games: the 320,000 of the small test again, and 960,000 new ones.
#   3. Two networks are trained on all of them, from different beginnings.
#   4. Each plays the teacher at a fixed number of positions a move. The
#      better one then plays the teacher on the clock.
# `prepare.sh` makes the folder it runs in:
#   source.tar.gz   the source of everything
#   candidate.kira  the network from the small test
#   settings        games= (in each of the four sets), epochs=, first= and
#                   last= (most games in the two matches on the clock),
#                   fixed= (games of the others); for a trial at home also
#                   programs= (a folder of programs already built, so that
#                   nothing is installed), at-once=, tc= and seconds=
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
mkdir -p "$out" src bin data
plain_bench=1415176

log() { echo "[$(date -u +%H:%M:%S)] $*"; }
setting() { sed -n "s/^$1=//p" settings; }
left() { echo $((stop - $(date +%s))); }

# Stores what there is so far under this server's name. The exit code goes in
# too, so that a pack fetched before the last one is still complete.
pack() {
    [ -n "$programs" ] && return 0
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
    [ -n "$programs" ] && { cp "$programs"/* bin; return; }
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

build() {
    local counted
    if [ -z "$programs" ]; then
        # shellcheck source=/dev/null
        . "$HOME/.cargo/env"
        (
            cd src
            CARGO_TARGET_DIR=target cargo build --quiet --release --locked \
                -p calvin -p levy -p kira-datagen < /dev/null
            RUSTFLAGS="-C target-cpu=x86-64-v3" CARGO_TARGET_DIR=target-v3 \
                cargo build --quiet --release --locked -p kira-train < /dev/null
        )
        cp src/target/release/{calvin,levy,kira-datagen} bin
        cp src/target-v3/release/kira-train bin
    fi
    counted=$(bin/calvin bench < /dev/null | awk '{ print $1 }')
    [ "$counted" = "$plain_bench" ] || { log "bench $counted is not right"; return 1; }
    engine_with "$job/candidate.kira" calvin-candidate
}

# Builds the engine with another network inside, for matches on the clock, and
# checks that it plays like the plain engine told to load that network. Each has
# a build folder of its own: in a shared one, Cargo took the engine before it for
# this one.
engine_with() {
    local network=$1 name=$2 inside loaded
    if [ -n "$programs" ] && [ -f "$programs/$name" ]; then
        return 0 # A stand-in, already copied.
    else
        mkdir -p "src-$name"
        tar xzf source.tar.gz -C "src-$name"
        cp "$network" "src-$name/networks/kira-15.kira"
        (cd "src-$name" && CARGO_TARGET_DIR=target cargo build --quiet --release --locked -p calvin < /dev/null)
        cp "src-$name/target/release/calvin$exe" "bin/$name$exe"
    fi
    inside=$(think "bin/$name$exe" "")
    loaded=$(think "bin/calvin$exe" "$network")
    if [ -z "$inside" ] || [ "$inside" != "$loaded" ] || [ "$inside" = "$(think "bin/calvin$exe" "")" ]; then
        log "$name does not play with its network"
        return 1
    fi
    log "$name plays with $(basename "$network")"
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
        FASTCHESS=$job/bin/fastchess exec timeout --signal=TERM --kill-after=60 "$(left)" \
            "$job/bin/levy" "$task" --name "$name" "$@"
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

# A match on the clock between two engines in bin, with bounds [0, 10].
on_the_clock() {
    levy match "$1" --new "$job/bin/$2$exe" --old "$job/bin/$3$exe" --games "$4" \
        --at-once "$at_once" --tc "$tc" --about "$5; $where"
}

choose_teacher() {
    on_the_clock clock-candidate calvin-candidate calvin "$first" \
        "step D3: the network from 27 million positions against kira-15"
    teacher=$job/src/networks/kira-15.kira
    teacher_engine=calvin
    if grep -q '^decision: passed' "$out/clock-candidate.txt" 2> /dev/null; then
        teacher=$job/candidate.kira
        teacher_engine=calvin-candidate
    fi
    log "the teacher is $(basename "$teacher")" | tee -a "$out/summary.txt"
}

# Set 21 is the one of the small test, played by kira-15. It must come out the
# same. The other three are played by the teacher.
make_games() {
    local seed player made
    for seed in 21 22 23 24; do
        player=$teacher
        [ "$seed" = 21 ] && player=$job/src/networks/kira-15.kira
        log "$seed by $(basename "$player"): $(bin/kira-datagen --network "$player" --threads "$(nproc)" \
            --seed "$seed" --games "$games" --nodes 2000 --out "data/$seed.data")" | tee -a "$out/games.txt"
        made=$(git hash-object --no-filters "data/$seed.data")
        echo "$seed.data $made" >> "$out/games.txt"
        if [ "$seed" = 21 ] && [ -z "$programs" ] && [ "$made" != "$known" ]; then
            log "WARNING: set 21 is not the one of the small test" | tee -a "$out/summary.txt"
        fi
    done
}

learn() {
    local seed
    for seed in 1 2; do
        log "training network $seed"
        bin/kira-train --data data/21.data,data/22.data,data/23.data,data/24.data --seed "$seed" \
            --epochs "$epochs" --rate 0.001 --out "$out/all-seed$seed.kira" > "$out/all-seed$seed.log"
        tail -n 2 "$out/all-seed$seed.log"
        pack unfinished
    done
}

# The Elo that a match without a test estimated, or nothing.
elo() { sed -n '1s/^Elo: \([^ ]*\) .*/\1/p' "$out/$1.txt" 2> /dev/null || true; }

compare() {
    local seed best
    for seed in 1 2; do
        levy networks "fixed-seed$seed" --engine "$job/bin/calvin$exe" --new "$out/all-seed$seed.kira" \
            --old "$teacher" --games "$fixed" --at-once "$(($(nproc) - 1))" \
            --about "step D3: a network from all four sets against the teacher"
    done
    best=1
    if awk -v a="$(elo fixed-seed1)" -v b="$(elo fixed-seed2)" \
        'BEGIN { exit !(b != "" && (a == "" || b + 0 > a + 0)) }'; then
        best=2
    fi
    log "the better network is all-seed$best.kira" | tee -a "$out/summary.txt"
    engine_with "$out/all-seed$best.kira" calvin-all
    on_the_clock clock-all calvin-all "$teacher_engine" "$last" \
        "step D3: the network from all four sets against the teacher"
}

programs=$(setting programs)
trap 'pack $?' EXIT
exe=
if [ "${OS:-}" = Windows_NT ]; then
    exe=.exe
    job=$(cygpath -m "$job")
    out=$job/results
fi
known=5d77242cdb6589591cf17f46abfc1efb457cbd16
games=$(setting games)
epochs=$(setting epochs)
first=$(setting first)
last=$(setting last)
fixed=$(setting fixed)
tc=$(setting tc)
tc=${tc:-8+0.08}
at_once=$(setting at-once)
at_once=${at_once:-$(($(nproc) - 2))}
failed=0
if [ -n "$programs" ]; then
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
stage choose_teacher
stage make_games
stage learn
stage compare
log "all done"
exit "$failed"
