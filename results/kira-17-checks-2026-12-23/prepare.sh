#!/bin/sh
# SPDX-FileCopyrightText: 2026 David Moore
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Puts together the folder for `cargo xtask cloud run`. Run it from the top of
# the repository: sh results/kira-17-checks-2026-12-23/prepare.sh COMMIT
# It rents nothing.
set -eu
commit=$(git rev-parse --short "$1^{commit}")
tool=results/game-review-tool
folder=target/cloud-jobs/kira-17-checks
mkdir -p target/cloud-jobs
mkdir "$folder" # Fails if it exists: it may hold results.
cp results/kira-17-checks-2026-12-23/job.sh "$tool/review.py" "$tool/opponents.txt" "$tool/positions.jsonl" "$folder"
cp results/game-review-2026-12-23/calvin-0.4.0.json "$folder/before.json"
printf 'commit=%s\nbench=1567227\nbench-values=1566823\nbench-release=1415176\nvalues-games=3000\ntc=120+1\nrounds=50\n' "$commit" > "$folder/settings"
git -c core.autocrlf=false archive --format=tar.gz -o "$folder/source.tar.gz" "$commit"
git -c core.autocrlf=false archive --format=tar.gz -o "$folder/release.tar.gz" v0.4.0
echo "$folder"
