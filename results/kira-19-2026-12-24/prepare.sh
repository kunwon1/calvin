#!/bin/sh
# SPDX-FileCopyrightText: 2026 David Moore
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Puts together the folder for `cargo xtask cloud run`. Run it from the top of
# the repository: sh results/kira-19-2026-12-24/prepare.sh COMMIT
# It rents nothing and starts nothing.
set -eu
here=results/kira-19-2026-12-24
commit=$(git rev-parse --verify "$1^{commit}")
bench=$(git log --format=%B "$commit" | sed -n 's/^Bench: //p' | head -n 1)
folder=target/cloud-jobs/kira-19
mkdir -p target/cloud-jobs
mkdir "$folder" # Fails if it exists: it may hold results.
cp "$here/job.sh" "$folder"
printf 'bench=%s\nsets=25 26 27 28 29 30 31 32\ngames=320000\nepochs=10\nclock=6000\n' "$bench" > "$folder/settings"
git -c core.autocrlf=false archive --format=tar.gz -o "$folder/source.tar.gz" "$commit"
echo "$commit" > "$folder/commit"
echo "$folder"
