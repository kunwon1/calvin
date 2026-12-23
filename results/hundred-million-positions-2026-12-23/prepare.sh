#!/bin/sh
# SPDX-FileCopyrightText: 2026 David Moore
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Puts together the folder for `cargo xtask cloud run`. Run it from the top of
# the repository: sh results/hundred-million-positions-2026-12-23/prepare.sh COMMIT
# It rents nothing and starts nothing.
set -eu
here=results/hundred-million-positions-2026-12-23
commit=$(git rev-parse --verify "$1^{commit}")
folder=target/cloud-jobs/hundred-million
[ "$(git hash-object --no-filters $here/candidate.kira)" = c491bd34e215440b08c915564f0b46064c877347 ]
mkdir -p target/cloud-jobs
mkdir "$folder" # Fails if it exists: it may hold results.
cp "$here/job.sh" "$here/candidate.kira" "$folder"
printf 'games=320000\nepochs=10\nfirst=4000\nlast=8000\nfixed=8000\n' > "$folder/settings"
git -c core.autocrlf=false archive --format=tar.gz -o "$folder/source.tar.gz" "$commit"
echo "$commit" > "$folder/commit"
echo "$folder"
