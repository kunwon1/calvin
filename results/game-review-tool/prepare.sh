#!/bin/sh
# SPDX-FileCopyrightText: 2026 David Moore
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Puts together the folder for `cargo xtask cloud run`, to review one commit.
# Run it from the top of the repository:
#   sh results/game-review-tool/prepare.sh COMMIT BENCH [BEFORE]
# BENCH is the count its `bench` must give; BEFORE the numbers.json of the
# review to compare with, Calvin 0.3.0's if left out. It rents nothing.
set -eu
here=results/game-review-tool
[ $# -ge 2 ] || { echo "usage: prepare.sh COMMIT BENCH [BEFORE]" >&2; exit 2; }
commit=$(git rev-parse --short "$1^{commit}")
folder=target/cloud-jobs/review-$commit
mkdir -p target/cloud-jobs
mkdir "$folder" # Fails if it exists: it may hold results.
cp "$here/job.sh" "$here/review.py" "$here/opponents.txt" "$here/positions.jsonl" "$folder"
cp "${3:-$here/calvin-0.3.0.json}" "$folder/before.json"
printf 'commit=%s\nbench=%s\ntc=120+1\nrounds=50\n' "$commit" "$2" > "$folder/settings"
git -c core.autocrlf=false archive --format=tar.gz -o "$folder/source.tar.gz" "$commit"
echo "$folder"
