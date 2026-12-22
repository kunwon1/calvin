#!/bin/bash
# How each job above was run, from the repository's root: rent one C3-64 that
# deletes itself after the given hours, copy the job folder to it, wait, bring
# back its results, and delete the server. Needs OVH's ovhcloud program, logged
# in, named by OVHCLOUD; see CONTRIBUTING.md.
x="cargo xtask"
echo yes | $x cloud up c3-64 5
$x cloud run target/cloud-jobs/gauntlet
$x cloud status
