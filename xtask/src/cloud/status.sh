#!/bin/bash
# SPDX-FileCopyrightText: 2026 David Moore
# SPDX-License-Identifier: GPL-3.0-or-later

# Uploads a short status of the server and its job to the one file in the
# storage container that its link allows, so that `cargo xtask cloud status`
# can show it with nothing connected to the server: at once whenever it
# changes (a job starting, a new stage, new log lines, the job ending), and
# every 5 minutes otherwise, so a silent server is known to be alive. Given
# `once`, uploads one status and stops.
#
# `cargo xtask cloud up` installs it as a service. A failed upload is tried
# again at the next look, 20 seconds later.

set -u
set -a
# shellcheck source=/dev/null
. "${CALVIN_REAPER_ENV:-/etc/calvin/reaper.env}"
set +a

link_file="${CALVIN_STATUS_LINK:-/etc/calvin/status-link}"
job="${CALVIN_JOB:-/home/ubuntu/job}"
curl="${CALVIN_CURL:-curl}"

# What the job is doing; the part that, changed, is worth telling at once.
job_state() {
    if [ ! -d "$job" ]; then
        echo "job: none yet"
    elif [ -f "$job/exit-code" ]; then
        echo "job: ended with exit code $(cat "$job/exit-code")"
    else
        echo "job: running"
    fi
    if [ -f "$job/stage" ]; then
        echo "stage: $(cat "$job/stage")"
    fi
    if [ -f "$job/job.log" ]; then
        echo "log:"
        tail -n 5 "$job/job.log" | sed 's/^/  /'
    fi
}

describe() {
    local now left
    now=$(date +%s)
    left=$(((CALVIN_DEADLINE - now) / 60))
    echo "server: $CALVIN_NAME"
    echo "at: $(date -u +%Y-%m-%dT%H:%M:%SZ), up $(($(cut -d. -f1 /proc/uptime 2>/dev/null || echo 0) / 60)) minutes, deadline in $left minutes"
    job_state
}

upload() {
    local file sent
    file=$(mktemp)
    describe > "$file"
    "$curl" --fail --silent --show-error --upload-file "$file" "$(cat "$link_file")"
    sent=$?
    rm -f "$file"
    return $sent
}

if [ "${1:-}" = once ]; then
    upload
    exit
fi
told=""
told_at=0
while true; do
    state=$(job_state)
    if [ "$state" != "$told" ] || [ $(($(date +%s) - told_at)) -ge 300 ]; then
        if upload; then
            told=$state
            told_at=$(date +%s)
        else
            echo "status upload failed; trying again in 20 seconds"
        fi
    fi
    sleep 20
done
