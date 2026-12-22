#!/bin/bash
# The outside yardstick (decision 42): Calvin 0.3.0 ("new", inputs/new.tar.gz)
# and 0.2.0 ("old", inputs/old.tar.gz) each play six other engines, one match
# per pairing. Settings, one per line in `settings`: tc= (fastchess -each tc),
# rounds= (pairs of games per pairing), skip= (pairings already played, as
# which:name, space-separated).
#
# Approved downloads: build tools from Ubuntu, Rust through rustup, fastchess
# 1.8.3 checked against its published fingerprint, as for the earlier jobs;
# and, approved by David 2026-12-21, Lynx and Blunder (MIT) from their authors'
# GitHub releases, checked against the fingerprints taken when they were first
# downloaded. Opponents only: nothing of theirs goes into Calvin.
#
# The network check: only "new" (0.3.0) plays, with its old network kira-9
# loaded through EvalFile, so its scores can be set beside kira-15's.

set -euo pipefail
cd "$(dirname "$0")"
job=$(pwd)
out=$job/results
mkdir -p "$out" bin dl
cores=$(nproc)
tc=$(sed -n 's/^tc=//p' settings)
rounds=$(sed -n 's/^rounds=//p' settings)
skip=" $(sed -n 's/^skip=//p' settings) "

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

# name, URL, SHA-256, path of the program inside the zip
opponents=(
    "lynx-0.19.0 https://github.com/lynx-chess/Lynx/releases/download/v0.19.0/Lynx-0.19.0-linux-x64.zip 1c0c9a3e3853e60407c74f06aa0b5b3fefb3a52cbc856d418e0192da0793a9cc Lynx.Cli"
    "lynx-1.3.0 https://github.com/lynx-chess/Lynx/releases/download/v1.3.0/Lynx-1.3.0-linux-x64.zip 407ed9e3e49a38c05391b8c66d099c8ba8dbf778842bc3e54d6213182064b84b Lynx.Cli"
    "blunder-7.1.0 https://github.com/deanmchris/blunder/releases/download/v7.1.0/blunder-7.1.0.zip 59670c5290e00e8ab89ef9413ceb3aa7e14665bb97e2df0c3b24da108133dd3e blunder-7.1.0/linux/blunder"
    "blunder-8.0.0 https://github.com/deanmchris/blunder/releases/download/v8.0.0/blunder-8.0.0.zip 497594e07a406c6993a98354d7fab448c6c670c3734e811ebe4ef750a57b14eb blunder-8.0.0/linux/blunder-8.0.0-avx2"
)

setup() {
    local apt=(sudo DEBIAN_FRONTEND=noninteractive apt-get -o DPkg::Lock::Timeout=900 -qq)
    "${apt[@]}" update
    "${apt[@]}" install -y build-essential unzip > /dev/null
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

    local entry name url sum inner
    for entry in "${opponents[@]}"; do
        read -r name url sum inner <<< "$entry"
        curl -fsSL -o "dl/$name.zip" "$url"
        echo "$sum  dl/$name.zip" | sha256sum --check --quiet
        mkdir -p "engines/$name"
        unzip -q "dl/$name.zip" -d "engines/$name"
        # MinimalChess's folders have spaces in their names.
        find "engines/$name" -depth -name "* *" -execdir bash -c 'mv "$0" "${0// /_}"' {} \;
        chmod +x "engines/$name/$inner"
        # Lynx writes log files by default; thirty copies at once need not.
        if [ -f "engines/$name/appsettings.json" ]; then
            sed -i 's/"EnableLogging": true/"EnableLogging": false/' "engines/$name/appsettings.json"
            # Lynx announces check options with a default of "False" or
            # "True", which fastchess refuses; lower-case them on the way out.
            # Nothing else passes through changed.
            cat > "engines/$name/run.sh" <<WRAP
#!/bin/bash
cd "\$(dirname "\$0")"
./$inner | sed -u 's/ type check default False/ type check default false/; s/ type check default True/ type check default true/'
WRAP
            chmod +x "engines/$name/run.sh"
        fi
        # Each opponent must answer uci cleanly before any match.
        local program=$inner
        [ -f "engines/$name/run.sh" ] && program=run.sh
        local answer
        answer=$(cd "engines/$name" && { printf 'uci\n'; sleep 10; printf 'isready\n'; sleep 5; printf 'quit\n'; } | timeout 40 "./$program" 2>&1 || true)
        if grep -q uciok <<< "$answer" && grep -q readyok <<< "$answer" && ! grep -q -E "default (False|True)" <<< "$answer"; then
            echo "$name ok ($program)" >> "$out/opponents.txt"
        else
            echo "$name FAILED its uci check" >> "$out/opponents.txt"
            printf '%s\n' "$answer" > "$out/$name-uci.txt"
        fi
    done
}

build() {
    # shellcheck source=/dev/null
    . "$HOME/.cargo/env"
    local which
    for which in old new; do
        mkdir -p "src/$which"
        tar xzf "inputs/$which.tar.gz" -C "src/$which"
        (cd "src/$which" && cargo build --quiet --release --locked --package calvin)
        cp "src/$which/target/release/calvin" "bin/calvin-$which"
        echo "$which: $(bin/calvin-$which bench | tail -1)" >> "$out/bench.txt"
    done
    # Calvin says so if a network will not load; record what it answers.
    echo "kira-9 load: $(printf 'setoption name EvalFile value %s\nisready\nquit\n' "$job/src/new/networks/kira-9.kira" | bin/calvin-new | tr '\n' ' ')" >> "$out/bench.txt"
}

# One pairing: Calvin `which` against opponent `name`.
pairing() {
    local which=$1 entry=$2 name url sum inner options program
    read -r name url sum inner <<< "$entry"
    case $skip in *" $which:$name "*) log "skipping $which vs $name, already played"; return ;; esac
    if grep -q "^$name FAILED" "$out/opponents.txt"; then
        echo "== calvin-$which vs $name: skipped, it failed its uci check" | tee -a "$out/summary.txt"
        return
    fi
    program=$inner
    [ -f "engines/$name/run.sh" ] && program=run.sh
    options=""
    case $name in lynx-*) options="option.Hash=16 option.Threads=1" ;; blunder-*) options="option.Hash=16" ;; esac
    # shellcheck disable=SC2086
    bin/fastchess \
        -engine cmd="$job/bin/calvin-$which" name="calvin-$which-kira9" option.Hash=16 \
            option.EvalFile="$job/src/new/networks/kira-9.kira" \
        -engine cmd="$job/engines/$name/$program" dir="$job/engines/$name" name="$name" $options \
        -each tc="$tc" -rounds "$rounds" -games 2 -repeat \
        -concurrency $((cores - 2)) -recover \
        -openings file="$job/src/old/openings/8moves_v3.pgn" format=pgn order=random -srand 47 \
        -pgnout file="$out/$which-vs-$name.pgn" > "$out/$which-vs-$name.txt" 2>&1 || true
    {
        echo "== calvin-$which vs $name, tc=$tc"
        grep -E "^(Elo|Games|Ptnml)" "$out/$which-vs-$name.txt" | tail -3 || true
        echo "lost on time: $(grep -c "loses on time" "$out/$which-vs-$name.txt" || true)"
        echo "crashes or illegal moves: $(grep -c -i -E "illegal|crash|disconnect" "$out/$which-vs-$name.txt" || true)"
    } | tee -a "$out/summary.txt"
}

matches() {
    local which entry
    for which in new; do
        for entry in "${opponents[@]}"; do
            pairing "$which" "$entry"
        done
    done
}

log "on $cores processors: $tc, $rounds pairs of games per pairing"
stage setup setup
stage build build
stage matches matches
log "all done"
