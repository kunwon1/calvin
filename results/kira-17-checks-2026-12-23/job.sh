#!/bin/bash
# SPDX-FileCopyrightText: 2026 David Moore
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Runs on the rented server. It is the job of `results/game-review-tool/` with
# one stage more, `matches`: two matches on the clock through Levy, before the
# games against other engines.
#   piece-values  the build against itself with the piece values of kira-15,
#                 bounds [-5, 0]
#   release       the build against release 0.4.0 at 30 s + 0.3, 300 games
#
# The rest is as there: one build of Calvin plays the seven outside
# engines, Stockfish judges its moves (decision 45: judging only), and
# review.py works out every measure. `prepare.sh` makes the folder it runs in.
#
# Results are stored after every opponent and every step of the review. No
# opponent is started or carried on past the time the review itself needs.
#
# Downloads, all as for the earlier jobs: build tools and Python from Ubuntu,
# Rust through rustup, python-chess 2.0.0 from PyPI, and, checked against
# their fingerprints, fastchess 1.8.3, Stockfish 19, and Lynx and Blunder
# from their authors' releases. Nothing of theirs goes into Calvin.
set -euo pipefail
cd "$(dirname "$0")"
job=$(pwd)
out=$job/results
margin=1200     # Seconds before the deadline by which all is stored.
for_review=2700 # Seconds kept for the review after the games.
least=1800      # Seconds that must be left to start an opponent.
every=300       # Seconds between reports on a match.
mkdir -p "$out/games" "$out/review" bin dl engines src

log() { echo "[$(date -u +%H:%M:%S)] $*"; }
setting() { sed -n "s/^$1=//p" settings; }

# Stores what there is so far under this server's name. The exit code goes in
# too, so that a pack fetched before the last one is still complete.
pack() {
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

# name, address, SHA-256: downloads to dl/name and checks it.
fetch() {
    curl -fsSL --retry 5 -o "dl/$1" "$2"
    echo "$3  dl/$1" | sha256sum --check --quiet
}

setup() {
    local apt=(sudo DEBIAN_FRONTEND=noninteractive apt-get -o DPkg::Lock::Timeout=900 -qq)
    "${apt[@]}" update
    "${apt[@]}" install -y build-essential git unzip python3-venv > /dev/null
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs |
        sh -s -- -y --profile minimal --default-toolchain none > /dev/null
    python3 -m venv venv
    venv/bin/pip install --quiet chess==2.0.0
    fetch fastchess.tar \
        https://github.com/Disservin/fastchess/releases/download/v1.8.3-alpha/fastchess-linux-x86-64.tar \
        7ab4879eda78de88f210d87c04c65f9ea274d20e18d4f1745c6a3ddd8ef35d7e
    mkdir -p dl/fastchess
    tar xf dl/fastchess.tar -C dl/fastchess
    find dl/fastchess -type f -name fastchess -exec cp {} bin/fastchess \;
    fetch stockfish.tar.gz \
        https://github.com/official-stockfish/Stockfish/releases/download/sf_19/stockfish-linux-x86-64-universal.tar.gz \
        9defc0d4e55d49c65a6d042f3e571a39fcea499ade6dbe741b53b8c65e03611f
    tar xzf dl/stockfish.tar.gz -C dl
    cp dl/stockfish/stockfish-linux-x86-64-universal bin/stockfish
    chmod +x bin/fastchess bin/stockfish
    local name url sum inner
    while read -r name url sum inner; do
        fetch "$name.zip" "$url" "$sum"
    done < opponents.txt
    lscpu > "$out/lscpu.txt"
}

# Unpacks every opponent and sees that it answers, before any match.
opponents() {
    local name url sum inner answer good=0
    while read -r name url sum inner; do
        mkdir -p "engines/$name"
        unzip -qo "dl/$name.zip" -d "engines/$name"
        chmod +x "engines/$name/$inner"
        if [ -f "engines/$name/appsettings.json" ]; then
            # Lynx: no log files, and its check options' defaults in the
            # lower case that fastchess insists on.
            sed -i 's/"EnableLogging": true/"EnableLogging": false/' "engines/$name/appsettings.json"
            printf '#!/bin/bash\ncd "$(dirname "$0")"\n./%s | sed -u "%s"\n' "$inner" \
                's/ type check default False/ type check default false/; s/ type check default True/ type check default true/' \
                > "engines/$name/run.sh"
        else
            printf '#!/bin/bash\ncd "$(dirname "$0")"\nexec ./%s\n' "$inner" > "engines/$name/run.sh"
        fi
        chmod +x "engines/$name/run.sh"
        # Blunder 8.0.0 needs seconds before it answers.
        answer=$({ printf 'uci\n'; sleep 10; printf 'isready\n'; sleep 5; printf 'quit\n'; } |
            timeout 40 "engines/$name/run.sh" 2>&1 || true)
        if grep -q uciok <<< "$answer" && grep -q readyok <<< "$answer" &&
            ! grep -qE 'default (False|True)' <<< "$answer"; then
            echo "$name ok" >> "$out/opponents.txt"
            good=$((good + 1))
        else
            echo "$name FAILED its check" | tee -a "$out/opponents.txt"
            printf '%s\n' "$answer" > "$out/$name-uci.txt"
        fi
    done < opponents.txt
    [ "$good" -gt 0 ]
}

build() {
    # shellcheck source=/dev/null
    [ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
    tar xzf source.tar.gz -C src
    (cd src && CARGO_TARGET_DIR=target cargo build --quiet --release --locked --package calvin < /dev/null)
    cp src/target/release/calvin bin/calvin
    local turn
    for turn in 1 2 3 4 5; do
        bin/calvin bench < /dev/null | tee -a "$out/bench.txt"
    done
    if [ "$(awk 'NR == 1 { print $1 }' "$out/bench.txt")" != "$(setting bench)" ]; then
        log "bench is not $(setting bench)"
        return 1
    fi
    (cd src && CARGO_TARGET_DIR=target cargo build --quiet --release --locked --package levy < /dev/null)
    cp src/target/release/levy bin/levy
    # Each in a folder of its own, so that Cargo cannot take one for another.
    mkdir -p src-values src-release
    tar xzf source.tar.gz -C src-values
    sed -i 's/^\(pub const PIECE_VALUES: \[i16; 5\] = \).*/\1[84, 277, 320, 461, 840];/' \
        src-values/crates/calvin-search/src/piece_values.rs
    tar xzf release.tar.gz -C src-release
    local name counted
    for name in values release; do
        (cd "src-$name" && CARGO_TARGET_DIR=target cargo build --quiet --release --locked --package calvin < /dev/null)
        cp "src-$name/target/release/calvin" "bin/calvin-$name"
        counted=$("bin/calvin-$name" bench < /dev/null | awk '{ print $1 }')
        log "calvin-$name: bench $counted"
        [ "$counted" = "$(setting "bench-$name")" ] || { log "it should be $(setting "bench-$name")"; return 1; }
    done
}

# One match through Levy. Whatever goes wrong in it, the job goes on.
levy() {
    local name=$1 old=$2 code=0
    shift 2
    log "$name: start"
    (
        cd src
        FASTCHESS=$job/bin/fastchess exec timeout --signal=TERM --kill-after=60 7200 \
            "$job/bin/levy" match --name "$name" --new "$job/bin/calvin" --old "$job/bin/$old" \
            --at-once "$at_once" "$@"
    ) > "$out/$name.log" 2>&1 < /dev/null || code=$?
    if [ "$code" = 0 ]; then
        cp "src/results/$name.txt" "$out"
        head -n 4 "$out/$name.txt" | sed "s/^/$name: /" | tee -a "$out/summary.txt"
    else
        failed=1
        echo "$name: FAILED with code $code: $(tail -n 1 "$out/$name.log")" | tee -a "$out/summary.txt"
    fi
    if [ -f "src/target/levy/$name.pgn" ]; then gzip -c "src/target/levy/$name.pgn" > "$out/$name.pgn.gz"; fi
    pack unfinished
}

matches() {
    levy piece-values calvin-values --elo0=-5 --elo1=0 --games "$(setting values-games)" \
        --about "kira-17 with its own piece values against kira-17 with those of kira-15; a rented OVH C3-64, nothing else running"
    levy release calvin-release --tc 30+0.3 --games 300 --elo0=0 --elo1=1 \
        --about "the build with kira-17 against release 0.4.0: 300 games whatever the score, so the bounds are only a formality; a rented OVH C3-64, nothing else running"
}

# Calvin's wins, losses and draws in a record, and games lost on time.
score() {
    awk '/^\[White "calvin"/ { white = 1 } /^\[Black "calvin"/ { white = 0 }
        /^\[Result "1-0"/ { if (white) won++; else lost++ }
        /^\[Result "0-1"/ { if (white) lost++; else won++ }
        /^\[Result "1\/2/ { drawn++ }
        /^\[Termination "time forfeit"/ { late++ }
        END { printf "%d games: %d won, %d lost, %d drawn, %d lost on time",
              won + lost + drawn, won, lost, drawn, late }' "$1"
}

# One opponent. Whatever goes wrong with it, the next one is still played.
play() {
    local name=$1 left pid code=0 reported record=$out/games/vs-$1.pgn options=(option.Hash=16)
    if ! grep -q "^$name ok" "$out/opponents.txt"; then
        echo "$name: not played, it failed its check" | tee -a "$out/summary.txt"
        return
    fi
    left=$((stop - $(date +%s)))
    if [ "$left" -lt "$least" ]; then
        echo "$name: not played, no time left" | tee -a "$out/summary.txt"
        return
    fi
    case $name in lynx-*) options+=(option.Threads=1) ;; esac
    log "$name: start, at most $((left / 60)) minutes"
    # The same openings in the same order as in the review of 2026-12-21.
    timeout --signal=TERM --kill-after=60 "$left" "$job/bin/fastchess" \
        -engine cmd="$job/bin/calvin" name=calvin option.Hash=16 \
        -engine cmd="$job/engines/$name/run.sh" name="$name" "${options[@]}" \
        -each tc="$(setting tc)" -rounds "$(setting rounds)" -games 2 -repeat \
        -concurrency "$at_once" -recover \
        -openings file="$job/src/openings/8moves_v3.pgn" format=pgn order=random -srand 47 \
        -pgnout file="$record" > "$out/$name.txt" 2>&1 < /dev/null &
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
    if [ -s "$record" ]; then
        echo "$name: $(score "$record")" | tee -a "$out/summary.txt"
    fi
    if [ "$code" != 0 ]; then
        failed=1
        echo "$name: ended early with code $code" | tee -a "$out/summary.txt"
    fi
    echo "  crashes or illegal moves: $(grep -viE 'illegal pv move' "$out/$name.txt" | grep -ciE 'illegal|crash|disconnect' || true)" |
        tee -a "$out/summary.txt"
    pack unfinished
}

games() {
    local name rest
    while read -r name rest; do
        play "$name"
    done < opponents.txt
    ls "$out"/games/*.pgn > /dev/null
}

# One step of the review, stored when it is done. A step that fails leaves its
# measures out of the report, but not the others.
step() {
    if venv/bin/python -I review.py "$@"; then
        pack unfinished
    else
        failed=1
        log "the step $1 FAILED"
    fi
}

review() {
    export CALVIN_SF=$job/bin/stockfish CALVIN_ENGINE=$job/bin/calvin WORKERS=$at_once
    local r=$out/review
    step analyse "$r/moves.jsonl" "$out"/games/*.pgn
    step classify "$r/moves.jsonl" "$r/blunders.jsonl"
    step deeper "$r/blunders.jsonl" "$r/deeper.jsonl"
    step judge positions.jsonl "$r/judged.jsonl"
    step search positions.jsonl "$r/searched.jsonl"
    venv/bin/python -I review.py report "$r" "$out"/games/*.pgn --before before.json > "$out/report.txt"
    head -n 12 "$out/report.txt"
}

cores=$(nproc)
at_once=$((cores - 2))
failed=0
deadline=$(sudo sed -n 's/^CALVIN_DEADLINE=//p' /etc/calvin/reaper.env)
[ -n "$deadline" ] || { log "no deadline found"; exit 1; }
stop=$((deadline - margin - for_review))
log "commit $(setting commit), $(setting tc), $(setting rounds) pairs of games an opponent, $at_once at once on $cores processors, games until $(date -u -d "@$stop" +%H:%M:%S)"
stage setup
stage opponents
stage build
stage matches
stage games
stage review
log "all done"
exit "$failed"
