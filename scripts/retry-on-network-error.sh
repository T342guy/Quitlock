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
# GitHub's runners. On GitHub, each retry and a final failure are
# annotations carrying what went wrong, which anyone can read on the run
# page, unlike the job log.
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

# What went wrong, from the output: Gradle's own "What went wrong" block,
# else the last lines. Kept short, as it goes in an annotation.
what_went_wrong() {
    local block
    block=$(awk '/^\* What went wrong:/ { on = 1; next } on && /^\* [A-Z]/ { exit } on' "$log" | grep -v '^[[:space:]]*$')
    [ -n "$block" ] || block=$(grep -v '^[[:space:]]*$' "$log" | tail -n 10)
    head -n 15 <<<"$block" | cut -c 1-300
}

# An annotation on GitHub, a plain line elsewhere: annotate warning|error <title> <message>.
annotate() {
    local title=$2 message=$3
    if [ "${GITHUB_ACTIONS:-}" = true ]; then
        # The workflow-command escapes (GitHub's toolkit): % first, then line
        # ends, and in the title also : and ,.
        message=${message//%/%25}
        message=${message//$'\r'/%0D}
        message=${message//$'\n'/%0A}
        title=${title//%/%25}
        title=${title//:/%3A}
        title=${title//,/%2C}
        echo "::$1 title=$title::$message"
    else
        echo "$1: $2: $message" >&2
    fi
}

name=$(basename "$1")
for try in 1 2 3; do
    "$@" 2>&1 | tee "$log"
    status=${PIPESTATUS[0]}
    [ "$status" -eq 0 ] && exit 0
    if ! grep -qE "$NETWORK" "$log"; then
        annotate error "$name failed" "$(what_went_wrong)"
        exit "$status"
    fi
    if [ "$try" -eq 3 ]; then
        annotate error "$name failed" "Failed three times, each time naming a network problem. The last time:"$'\n'"$(what_went_wrong)"
        exit "$status"
    fi
    wait=$((try == 1 ? 20 : 60))
    annotate warning "Network retry" "$name failed for want of the network; trying again in ${wait} seconds, try $((try + 1)) of 3."$'\n'"$(what_went_wrong)"
    sleep "$wait"
done
