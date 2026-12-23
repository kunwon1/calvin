#!/bin/sh
# SPDX-FileCopyrightText: 2026 David Moore
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Puts together the folder for `cargo xtask cloud run`. Run it from the top of
# the repository: sh results/server-matches-2026-12-22/prepare.sh a6 a8
# It rents nothing and starts nothing.
set -eu
here=results/server-matches-2026-12-22
[ $# -gt 0 ] || { echo "name the steps: a6, a8 or both" >&2; exit 2; }
folder=target/cloud-jobs/$(echo "$*" | tr ' ' '-')
mkdir -p target/cloud-jobs
mkdir "$folder" "$folder/patches" # Fails if it exists: it may hold results.
for step; do
    cat "$here/$step.txt" >> "$folder/matches.txt"
done
cp "$here/job.sh" "$here/builds.txt" "$folder"
cp results/search-rules-2026-12-22/*.patch "$folder/patches"
printf 'tc=8+0.08\ngames=20000\n' > "$folder/settings"
git -c core.autocrlf=false archive --format=tar.gz -o "$folder/source.tar.gz" cc03236
echo "$folder"
