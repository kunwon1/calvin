#!/bin/sh
# SPDX-FileCopyrightText: 2026 David Moore
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Puts together the folder for `cargo xtask cloud run`. Run it from the top of
# the repository: sh results/lessons-and-width-2026-12-23/prepare.sh COMMIT
# It rents nothing and starts nothing.
set -eu
here=results/lessons-and-width-2026-12-23
commit=$(git rev-parse --verify "$1^{commit}")
folder=target/cloud-jobs/lessons-and-width
mkdir -p target/cloud-jobs
mkdir "$folder" # Fails if it exists: it may hold results.
cp "$here/job.sh" "$folder"
printf 'games=320000\nepochs=10\nclock=6000\nfixed=8000\n' > "$folder/settings"
git -c core.autocrlf=false archive --format=tar.gz -o "$folder/source.tar.gz" "$commit"
# The games of kira-17 were played by this commit's search.
git -c core.autocrlf=false archive --format=tar.gz -o "$folder/player.tar.gz" 461c1da6ad2c30731471b06ca2338ebde6b2267d
echo "$commit" > "$folder/commit"
echo "$folder"
