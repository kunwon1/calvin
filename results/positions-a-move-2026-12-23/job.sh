#!/bin/bash
# SPDX-FileCopyrightText: 2026 David Moore
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Runs on the rented server: makes training games at 2,000, 5,000 and 10,000
# positions a move, trains networks on them and plays the networks against each
# other through Levy. `prepare.sh` makes the folder it runs in:
#   source.tar.gz  the source of everything
#   settings       bench= (the count the engine must have), unit= (games at
#                  10,000 positions a move), epochs= (times through those),
#                  games= (for each match); for a trial at home also
#                  programs= (a folder of programs already built, so that
#                  nothing is installed), at-once= and seconds=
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
                -p calvin -p levy -p kira-datagen -p kira-train < /dev/null
            RUSTFLAGS="-C target-cpu=x86-64-v3" CARGO_TARGET_DIR=target-v3 \
                cargo build --quiet --release --locked -p kira-train < /dev/null
        )
        cp src/target/release/{calvin,levy,kira-datagen} bin
        cp src/target/release/kira-train bin/kira-train-plain
        cp src/target-v3/release/kira-train bin
    fi
    counted=$(bin/calvin bench < /dev/null | awk '{ print $1 }')
    [ "$counted" = "$(setting bench)" ] || { log "bench $counted is not right"; return 1; }
}

# The same number of positions looked at for each of the three, so about the
# same cost: five times as many games at 2,000 a move as at 10,000.
make_games() {
    local nodes games
    for nodes in 2000 5000 10000; do
        games=$((unit * 10000 / nodes))
        [ $((unit * 10000 % nodes)) = 0 ] || return 1
        log "$nodes positions a move: $(bin/kira-datagen --network "$network" \
            --seed 21 --games "$games" --nodes "$nodes" --out "data/$nodes.data")" | tee -a "$out/games.txt"
        echo "$nodes.data $(git hash-object --no-filters "data/$nodes.data")" >> "$out/games.txt"
    done
    # The first positions of each, as many as the smallest file has.
    local least
    least=$(stat -c %s data/*.data | sort -n | head -n 1)
    for nodes in 2000 5000 10000; do
        head -c "$least" "data/$nodes.data" > "data/$nodes-few.data"
    done
    log "$((least / 32 - 1)) positions in each of the small files" | tee -a "$out/games.txt"
}

# Every network is trained for about as many steps: more often through fewer
# positions. The epoch that did best on games kept aside counts.
learn() {
    local seed nodes
    for seed in 1 2; do
        for nodes in 2000 5000 10000; do
            train "$nodes" "$seed" "data/$nodes.data" $((epochs * nodes / 10000))
            train "$nodes-few" "$seed" "data/$nodes-few.data" "$epochs"
        done
    done
}

train() {
    local name=$1-seed$2
    log "training $name"
    bin/kira-train --data "$3" --seed "$2" --epochs "$4" --rate 0.001 \
        --out "$out/$name.kira" > "$out/$name.log"
    tail -n 2 "$out/$name.log"
}

# Step D1: how fast the trainer is with more and fewer threads.
time_trainer() {
    local program threads
    for program in kira-train-plain kira-train; do
        for threads in 1 8 16 32; do
            [ "$threads" -gt "$(nproc)" ] && continue
            RAYON_NUM_THREADS=$threads "bin/$program" --data data/5000.data --epochs 1 \
                --out "data/timed-$program-$threads.kira" > data/timed.log
            echo "$program, $threads threads: $(sed -n '1p;2p' data/timed.log | tr '\n' ' ')" |
                tee -a "$out/trainer.txt"
        done
    done
    local different
    different=$(sha256sum data/timed-*.kira | awk '{ print $1 }' | sort -u | wc -l)
    echo "different networks among them, which should be 1: $different" | tee -a "$out/trainer.txt"
}

# Plays one match. Whatever goes wrong in it, the next one is still played.
play() {
    local name=$1 new=$2 old=$3 about=$4 code=0 record
    if [ "$(left)" -lt 60 ]; then
        echo "$name: not played, no time left" | tee -a "$out/summary.txt"
        return
    fi
    record=src/target/levy/$name.pgn
    (
        cd src
        FASTCHESS=$job/bin/fastchess exec timeout --signal=TERM --kill-after=60 "$(left)" \
            "$job/bin/levy" networks --name "$name" --engine "$engine" \
            --new "$new" --old "$old" --games "$games" --at-once "$at_once" --about "$about"
    ) > "$out/$name.log" 2>&1 < /dev/null || code=$?
    if [ "$code" = 0 ]; then
        cp "src/results/$name.txt" "$out"
        echo "$name: $(head -n 1 "$out/$name.txt")" | tee -a "$out/summary.txt"
    else
        failed=1
        echo "$name: FAILED with code $code: $(tail -n 1 "$out/$name.log")" | tee -a "$out/summary.txt"
    fi
    [ -f "$record" ] && gzip -c "$record" > "$out/$name.pgn.gz"
    pack unfinished
}

matches() {
    local seed pair new old
    # The question itself comes first, with both seeds.
    for seed in 1 2; do
        for pair in "5000 2000" "10000 2000" "10000 5000"; do
            read -r new old <<< "$pair"
            play "cost-$new-$old-seed$seed" "$out/$new-seed$seed.kira" "$out/$old-seed$seed.kira" \
                "step D3: training games at $new against $old positions a move, at equal cost"
        done
    done
    for seed in 1 2; do
        for pair in "5000 2000" "10000 2000"; do
            read -r new old <<< "$pair"
            play "few-$new-$old-seed$seed" "$out/$new-few-seed$seed.kira" "$out/$old-few-seed$seed.kira" \
                "step D3: training games at $new against $old positions a move, as many positions of each"
        done
    done
    for new in 2000 5000 10000; do
        play "kira15-$new" "$out/$new-seed1.kira" "$network" \
            "step D3: training games at $new positions a move, against the best network so far"
    done
}

programs=$(setting programs)
trap 'pack $?' EXIT
network=$job/src/networks/kira-15.kira
engine=$job/bin/calvin
[ "${OS:-}" = Windows_NT ] && engine=$engine.exe
unit=$(setting unit)
epochs=$(setting epochs)
games=$(setting games)
at_once=$(setting at-once)
at_once=${at_once:-$(($(nproc) - 1))}
failed=0
if [ -n "$programs" ]; then
    stop=$(($(date +%s) + $(setting seconds)))
else
    deadline=$(sudo sed -n 's/^CALVIN_DEADLINE=//p' /etc/calvin/reaper.env)
    [ -n "$deadline" ] || { log "no deadline found"; exit 1; }
    stop=$((deadline - margin))
fi
log "$at_once games at once on $(nproc) processors, until $(date -u -d "@$stop" +%H:%M:%S)"
stage setup
stage build
stage make_games
stage learn
stage time_trainer
stage matches
log "all done"
exit "$failed"
