#!/bin/bash
# SPDX-FileCopyrightText: 2026 David Moore
# SPDX-License-Identifier: GPL-3.0-or-later

# Deletes the server it runs on: at its deadline, or at once when given `now`.
#
# `cargo xtask cloud up` installs it as a service, with the server's own key
# in reaper.env. That key can only list and delete servers in the project.
# Every failure is retried; the watchdog on GitHub and the 12-hour limit
# stand behind it.

set -u
set -a
# shellcheck source=/dev/null
. "${CALVIN_REAPER_ENV:-/etc/calvin/reaper.env}"
set +a

cli="${CALVIN_OVHCLOUD:-/usr/local/bin/ovhcloud}"
release=https://github.com/ovh/ovhcloud-cli/releases/download/v0.17.2/ovhcloud-cli_Linux_x86_64.tar.gz
checksum=20ae9bdc88c8aa34d3874bbe66ebcb99887c57e125b82797adab3387b619de47

# OVH's program, checked against its published fingerprint.
fetch() {
    local folder
    folder=$(mktemp -d)
    curl -fsSL -o "$folder/cli.tar.gz" "$release" &&
        echo "$checksum  $folder/cli.tar.gz" | sha256sum --check --quiet &&
        tar xzf "$folder/cli.tar.gz" -C "$folder" ovhcloud &&
        mv "$folder/ovhcloud" "$cli" &&
        chmod 0755 "$cli"
    rm -rf "$folder"
}

until [ -x "$cli" ]; do
    fetch || sleep 30
done

if [ "${1:-}" != now ]; then
    while [ "$(date +%s)" -lt "$CALVIN_DEADLINE" ]; do
        sleep 60
    done
fi

delete() {
    local ids
    ids=$("$cli" cloud instance list --cloud-project "$CALVIN_PROJECT" \
        --filter "targetSpec.name==\"$CALVIN_NAME\"" -o id) || return 1
    [ -n "$ids" ] || return 1
    for id in $ids; do
        "$cli" cloud instance delete "$id" --cloud-project "$CALVIN_PROJECT" || return 1
    done
}

until delete; do
    echo "could not delete $CALVIN_NAME yet; trying again in 5 minutes"
    sleep 300
done
echo "asked OVH to delete $CALVIN_NAME"
