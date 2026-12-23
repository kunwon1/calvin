#!/bin/sh
# SPDX-FileCopyrightText: 2026 David Moore
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Puts together the folder for `cargo xtask cloud run`. Run it from the top of
# the repository: sh results/positions-a-move-2026-12-23/prepare.sh COMMIT
# It rents nothing and starts nothing.
set -eu
commit=$(git rev-parse --verify "$1^{commit}")
folder=target/cloud-jobs/positions-a-move
mkdir -p target/cloud-jobs
mkdir "$folder" # Fails if it exists: it may hold results.
cp results/positions-a-move-2026-12-23/job.sh "$folder"
printf 'bench=1415176\nunit=64000\nepochs=50\ngames=8000\n' > "$folder/settings"
git -c core.autocrlf=false archive --format=tar.gz -o "$folder/source.tar.gz" "$commit"
echo "$commit" > "$folder/commit"
echo "$folder"
