#!/bin/sh
# SPDX-FileCopyrightText: 2026 David Moore
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Puts together the folder for `cargo xtask cloud run`. Run it from the top of
# the repository: sh results/far-ahead-match-2026-12-23/prepare.sh
# It rents nothing and starts nothing.
set -eu
here=results/far-ahead-match-2026-12-23
folder=target/cloud-jobs/far-ahead
mkdir -p target/cloud-jobs
mkdir "$folder" "$folder/source" # Fails if it exists: it may hold results.
cp "$here/job.sh" "$here/builds.txt" "$here/matches.txt" "$folder"
printf 'games=20000\n' > "$folder/settings"
while read -r name commit _; do
    git -c core.autocrlf=false archive --format=tar.gz -o "$folder/source/$name.tar.gz" "$commit"
done < "$here/builds.txt"
echo "$folder"
