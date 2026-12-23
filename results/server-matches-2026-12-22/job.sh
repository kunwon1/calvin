#!/bin/bash
# SPDX-FileCopyrightText: 2026 David Moore
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Runs on the rented server: builds Calvin at commit cc03236 as it is and in
# each version the matches need, then plays them through Levy, one after
# another. `prepare.sh` makes the folder it runs in:
#   matches.txt   one match a line: name, new build, old build, what is asked
#   builds.txt    every build and the bench count it must have
#   settings      tc= and games= (the most for a match); for a trial at home
#                 also at-once=, seconds= (time for all of it) and fastchess=
#                 (a program already here, so that nothing is installed)
#
# Results are stored after every match, not only at the end. No match is
# started or carried on past the server's deadline, less a margin.
#
# Downloads, as for the earlier jobs: build tools from Ubuntu, Rust through
# rustup, fastchess 1.8.3 checked against its published fingerprint.
set -euo pipefail
cd "$(dirname "$0")"
job=$(pwd)
out=$job/results
margin=1200 # Seconds before the deadline by which all is stored.
least=900   # Seconds that must be left to start a match.
every=300   # Seconds between reports on a match.
mkdir -p "$out" bin src

log() { echo "[$(date -u +%H:%M:%S)] $*"; }
setting() { sed -n "s/^$1=//p" settings; }

# Stores what there is so far under this server's name. The exit code goes in
# too, so that a pack fetched before the last one is still complete.
pack() {
    [ -n "$(setting fastchess)" ] && return 0
    echo "$1" > code-so-far
    tar czf /tmp/so-far.tar.gz --ignore-failed-read \
        --transform 's/^code-so-far$/exit-code/' results job.log code-so-far &&
        curl --fail --silent --show-error --retry 5 --upload-file /tmp/so-far.tar.gz \
            "$(sudo cat /etc/calvin/results-link)" > /dev/null &&
        log "results so far are stored" || log "WARNING: could not store the results so far"
}
trap 'pack $?' EXIT

stage() {
    local started
    started=$(date +%s)
    echo "$1" > stage
    log "stage $1: start"
    "$1"
    echo "$1 $(($(date +%s) - started))" >> "$out/timings.txt"
    log "stage $1: done in $(($(date +%s) - started))s"
}

setup() {
    local given
    given=$(setting fastchess)
    if [ -n "$given" ]; then
        cp "$given" bin/fastchess
        return
    fi
    local apt=(sudo DEBIAN_FRONTEND=noninteractive apt-get -o DPkg::Lock::Timeout=900 -qq)
    "${apt[@]}" update
    "${apt[@]}" install -y build-essential git patch > /dev/null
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
    # shellcheck source=/dev/null
    [ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
    local name expected counted checks
    while read -r name expected; do
        # The unchanged build is always made: Levy and the openings are its.
        [ "$name" = main ] || cut -d' ' -f2,3 matches.txt | tr ' ' '\n' | grep -qxF -- "$name" || continue
        mkdir -p "src/$name"
        tar xzf source.tar.gz -C "src/$name"
        checks=true
        if [ "$name" = no-overflow-checks ]; then
            checks=false
        elif [ "$name" != main ]; then
            patch --quiet -p1 -d "src/$name" < "patches/$name.patch"
        fi
        (
            cd "src/$name"
            export CARGO_TARGET_DIR=target CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=$checks
            cargo build --quiet --release --locked --package calvin < /dev/null
        )
        cp "src/$name/target/release/calvin" "bin/$name"
        counted=$("bin/$name" bench < /dev/null | awk '{ print $1 }')
        echo "$name $counted" >> "$out/bench.txt"
        if [ "$counted" != "$expected" ]; then
            log "$name: bench $counted, not $expected"
            return 1
        fi
    done < builds.txt
    (cd src/main && CARGO_TARGET_DIR=target cargo build --quiet --release --locked --package levy < /dev/null)
}

# What overflow checks cost in speed, in turns, with nothing else running.
speed() {
    [ -f bin/no-overflow-checks ] || return 0
    local turn name
    for turn in 1 2 3 4 5 6 7 8 9 10; do
        for name in main no-overflow-checks; do
            echo "$turn $name $("bin/$name" bench)" >> "$out/speed.txt"
        done
    done
}

# Wins, losses and draws of the new build in a record, and games lost on time.
score() {
    awk '/^\[White "New"/ { white = 1 } /^\[White "Old"/ { white = 0 }
        /^\[Result "1-0"/ { if (white) won++; else lost++ }
        /^\[Result "0-1"/ { if (white) lost++; else won++ }
        /^\[Result "1\/2/ { drawn++ }
        /^\[Termination "time forfeit"/ { late++ }
        END { printf "%d games: %d won, %d lost, %d drawn, %d lost on time",
              won + lost + drawn, won, lost, drawn, late }' "$1"
}

# Plays one match. Whatever goes wrong in it, the next one is still played.
play() {
    local name=$1 new=$2 old=$3 about=$4 left pid code=0 reported record
    left=$((stop - $(date +%s)))
    if [ "$left" -lt "$least" ]; then
        echo "$name: not played, no time left" | tee -a "$out/summary.txt"
        return
    fi
    log "$name: start, at most $((left / 60)) minutes"
    record=src/main/target/levy/$name.pgn
    (
        cd src/main
        FASTCHESS=../../bin/fastchess exec timeout --signal=TERM --kill-after=60 "$left" \
            target/release/levy match "name=$name" "new=../../bin/$new" "old=../../bin/$old" \
            "tc=$tc" elo0=0 elo1=10 "games=$games" "at-once=$at_once" \
            "about=$about, commit cc03236; $where"
    ) > "$out/$name.log" 2>&1 < /dev/null &
    pid=$!
    reported=$(date +%s)
    while kill -0 "$pid" 2> /dev/null; do
        sleep 5
        if [ $(($(date +%s) - reported)) -ge "$every" ] && [ -f "$record" ]; then
            log "$name: $(score "$record")"
            reported=$(date +%s)
        fi
    done
    wait "$pid" || code=$?
    if [ "$code" = 0 ]; then
        cp "src/main/results/$name.txt" "$out"
        echo "$name: $(head -n 1 "$out/$name.txt")" | tee -a "$out/summary.txt"
        sed -n '2p;4p' "$out/$name.txt" | tee -a "$out/summary.txt"
    elif [ "$code" = 124 ] || [ "$code" = 137 ]; then
        sleep 10 # For fastchess to finish writing.
        echo "$name: stopped, out of time: undecided" | tee -a "$out/summary.txt"
    else
        failed=1
        echo "$name: FAILED with code $code: $(tail -n 1 "$out/$name.log")" | tee -a "$out/summary.txt"
    fi
    if [ -f "$record" ]; then
        echo "  $(score "$record")" | tee -a "$out/summary.txt"
        gzip -c "$record" > "$out/$name.pgn.gz"
    fi
    pack unfinished
}

matches() {
    local name new old about
    while read -r name new old about; do
        play "$name" "$new" "$old" "$about"
    done < matches.txt
}

cores=$(nproc)
tc=$(setting tc)
games=$(setting games)
at_once=$(setting at-once)
at_once=${at_once:-$((cores - 2))}
failed=0
if [ -n "$(setting seconds)" ]; then
    where="a trial"
    stop=$(($(date +%s) + $(setting seconds)))
    least=1
    every=10
else
    where="a rented OVH C3-64, nothing else running"
    deadline=$(sudo sed -n 's/^CALVIN_DEADLINE=//p' /etc/calvin/reaper.env)
    [ -n "$deadline" ] || { log "no deadline found"; exit 1; }
    stop=$((deadline - margin))
fi
log "$(wc -l < matches.txt) matches, $tc, $at_once games at once on $cores processors, until $(date -u -d "@$stop" +%H:%M:%S)"
stage setup
stage build
stage speed
stage matches
log "all done"
exit "$failed"
