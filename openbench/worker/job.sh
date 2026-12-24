#!/bin/bash
# SPDX-FileCopyrightText: 2026 David Moore
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Runs on a rented server: works for our OpenBench until it has nothing left to
# do. `prepare.sh` makes the folder it runs in, which holds:
#   settings   server=, user=; for a trial at home also client= (a program to
#              run in place of OpenBench's, so that nothing is installed)
#
# The password is never in that folder. The job waits for David to type it into
# the server, uses it from memory, and keeps it out of the log. OpenBench holds
# the results, so what is stored from here is only the log.
#
# Downloads: build tools from Ubuntu, Python libraries from PyPI, Rust through
# rustup, OpenBench's client at one commit, checked against its fingerprint. The client
# fetches fastchess and the openings that our OpenBench server names.
set -euo pipefail
cd "$(dirname "$0")"
margin=1200 # Seconds before the deadline by which the worker stops.
patience=1200 # Seconds to wait for the password.
commit=32e899ddfba4e014ea36a13c1c8e2b1960308df2
fingerprint=e42855b3ccb145c680a6b56291778061450b574a96f36e96ee2b350e4be79a8a
typed=/dev/shm/openbench-password
mkdir -p results

log() { echo "[$(date -u +%H:%M:%S)] $*"; }
setting() { sed -n "s/^$1=//p" settings; }
trap 'rm -f "$typed"' EXIT

setup() {
    local apt=(sudo DEBIAN_FRONTEND=noninteractive apt-get -o DPkg::Lock::Timeout=900 -qq)
    "${apt[@]}" update
    "${apt[@]}" install -y build-essential git python3-venv > /dev/null
    # Ubuntu's own zstandard is older than the client asks for.
    python3 -m venv python
    python/bin/pip install -q requests 'psutil>=5.9.5' 'py-cpuinfo>=9.0.0' 'zstandard>=0.23.0'
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs |
        sh -s -- -y --profile minimal --default-toolchain 1.100.1 > /dev/null
    # shellcheck source=/dev/null
    . "$HOME/.cargo/env"
    mkdir -p client
    curl -fsSL -o client/client.py \
        "https://raw.githubusercontent.com/AndyGrant/OpenBench/$commit/Client/client.py"
    echo "$fingerprint  client/client.py" | sha256sum --check --quiet
    lscpu > results/lscpu.txt
}

cores=$(nproc)
at_once=$((cores > 2 ? cores - 2 : 1)) # As many games at once as Levy plays.
client=$(setting client)
if [ -n "$client" ]; then
    stop=$(($(date +%s) + 40))
    patience=20
    program=(bash "$client")
else
    deadline=$(sudo sed -n 's/^CALVIN_DEADLINE=//p' /etc/calvin/reaper.env)
    [ -n "$deadline" ] || { log "no deadline found"; exit 1; }
    stop=$((deadline - margin))
    log "setup: start"
    setup
    log "setup: done"
    program=(python/bin/python client/client.py)
fi

log "waiting for the password"
until=$(($(date +%s) + patience))
until [ -s "$typed" ]; do
    [ "$(date +%s)" -lt "$until" ] || { log "no password came"; exit 1; }
    sleep 2
done
password=$(cat "$typed")
rm -f "$typed"
log "working with $at_once threads until $(date -u -d "@$stop" +%H:%M:%S) at the latest"

code=0
OPENBENCH_USERNAME=$(setting user) OPENBENCH_PASSWORD=$password OPENBENCH_SERVER=$(setting server) \
    PYTHONUNBUFFERED=1 timeout --signal=INT --kill-after=60 "$((stop - $(date +%s)))" \
    "${program[@]}" --threads "$at_once" --nsockets 1 --identity rented --fleet --only Calvin 2>&1 |
    while IFS= read -r line; do printf '%s\n' "${line//"$password"/(password)}"; done || code=$?
case $code in
0) log "nothing left to do" ;;
124 | 137) log "stopped, out of time; OpenBench keeps the results so far" ;;
*) log "the worker failed with code $code" ;;
esac
[ "$code" = 124 ] || [ "$code" = 137 ] || exit "$code"
