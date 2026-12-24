#!/bin/sh
# SPDX-FileCopyrightText: 2026 David Moore
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Puts together the folder for `cargo xtask cloud run`. Run it from the top of
# the repository: sh openbench/worker/prepare.sh https://NAME USER
# It rents nothing and starts nothing. NAME and USER stay out of the repository.
set -eu
server=${1:?give the address of the OpenBench website}
user=${2:?give the name of the workers account}
case $server in https://*) ;; *) echo "the address must start with https://" >&2; exit 1 ;; esac
folder=target/cloud-jobs/openbench-worker
mkdir -p target/cloud-jobs
mkdir "$folder" # Fails if it exists: it may hold results.
cp openbench/worker/job.sh "$folder"
printf 'server=%s\nuser=%s\n' "$server" "$user" > "$folder/settings"
echo "$folder"
