#!/bin/bash
# Stockfish analysis of Calvin 0.3.0's games (decision 45: analysis only).
# Every position after the opening book is evaluated at a fixed number of
# nodes, one Stockfish per processor; results/moves.jsonl has one line per
# Calvin move with the evaluation before and after it.
#
# Approved downloads: Python's venv and pip from Ubuntu, python-chess 2.0.0
# from PyPI (GPL-3.0, analysis tooling only), and Stockfish 19 from its
# official GitHub release, checked against the fingerprint taken here.

set -euo pipefail
cd "$(dirname "$0")"
job=$(pwd)
out=$job/results
mkdir -p "$out"
cores=$(nproc)

log() { echo "[$(date -u +%H:%M:%S)] $*"; }

stage() {
    local name=$1 started
    shift
    started=$(date +%s)
    echo "$name" > "$job/stage"
    log "stage $name: start"
    "$@"
    local took=$(($(date +%s) - started))
    echo "$name $took" >> "$out/timings.txt"
    log "stage $name: done in ${took}s"
}

setup() {
    local apt=(sudo DEBIAN_FRONTEND=noninteractive apt-get -o DPkg::Lock::Timeout=900 -qq)
    "${apt[@]}" update
    "${apt[@]}" install -y python3-venv > /dev/null
    python3 -m venv venv
    venv/bin/pip install --quiet chess==2.0.0
    curl -fsSL -o sf.tar.gz \
        https://github.com/official-stockfish/Stockfish/releases/download/sf_19/stockfish-linux-x86-64-universal.tar.gz
    echo "9defc0d4e55d49c65a6d042f3e571a39fcea499ade6dbe741b53b8c65e03611f  sf.tar.gz" |
        sha256sum --check --quiet
    tar xzf sf.tar.gz
    chmod +x stockfish/stockfish-linux-x86-64-universal
    printf 'uci\nisready\nquit\n' | stockfish/stockfish-linux-x86-64-universal | grep -E "^id name|readyok" > "$out/stockfish.txt"
}

analyse() {
    CALVIN_SF="$job/stockfish/stockfish-linux-x86-64-universal" \
        venv/bin/python -I analyse.py "$out/moves.jsonl" 250000 $((cores - 2)) inputs/games/*.pgn
}

log "on $cores processors"
stage setup setup
stage analyse analyse
log "all done"
