#!/usr/bin/env bash
# Runs a command, and runs it again when it failed for want of the network.
# For CI steps that download (Gradle's plugins and libraries, the RustSec
# advisory database), which fail now and then on shared runners for reasons
# that have nothing to do with the commit (docs/src/dev/testing.md, "In CI").
#
#   scripts/retry-on-network-error.sh <command> [args...]
#
# At most three tries, 20 then 60 seconds apart. Any other failure, such as
# a compile error or a failing test, fails at once: only output that names a
# network problem earns another try, so the patterns below are specific
# ("Connect timed out", not "timed out", which a test may print).
#
# The output is shown as it comes and copied to a temporary file to search:
# not /dev/stderr, which cannot be opened when it is a socket, as on
# GitHub's runners.
set -uo pipefail

[ $# -gt 0 ] || { echo "usage: $0 <command> [args...]" >&2; exit 2; }

NETWORK='Could not (resolve|GET|HEAD|download)|was not found in any of the following sources'
NETWORK+='|Connection (reset|refused)|Connect(ion)? timed out|Read timed out'
NETWORK+='|UnknownHostException|SocketTimeoutException|SocketException|SSLHandshakeException'
NETWORK+='|Temporary failure in name resolution|Network is unreachable|Could not resolve host'
NETWORK+='|Failed to connect to|Could not connect to server'
NETWORK+='|Received status code (429|5[0-9][0-9])|failed to fetch'

log=$(mktemp)
trap 'rm -f "$log"' EXIT

for try in 1 2 3; do
    "$@" 2>&1 | tee "$log"
    status=${PIPESTATUS[0]}
    [ "$status" -eq 0 ] && exit 0
    if [ "$try" -eq 3 ] || ! grep -qE "$NETWORK" "$log"; then
        exit "$status"
    fi
    wait=$((try == 1 ? 20 : 60))
    reason=$(grep -oE "$NETWORK" "$log" | head -n 1)
    message="$1 failed for want of the network ($reason); trying again in ${wait} seconds, try $((try + 1)) of 3"
    if [ "${GITHUB_ACTIONS:-}" = true ]; then
        # The workflow-command escapes (GitHub's toolkit): % first, then line ends.
        message=${message//%/%25}
        message=${message//$'\r'/%0D}
        message=${message//$'\n'/%0A}
        echo "::warning title=Network retry::$message"
    else
        echo "$message" >&2
    fi
    sleep "$wait"
done
