# Helpers for scripts/emulator-test.sh, sourced by it: running a test class
# with one retry, keeping what shows why one failed, reporting results (on
# GitHub as annotations, which anyone can read on the run page, and a
# summary table), and making the app device owner.
#
# Needs from the caller: APP, ADMIN, RUNNER, and REPORTS (an existing folder).
# Limits, in seconds, so that a hang is reported while there is still time to
# keep what shows why: one test, one try of a class (the slowest takes under
# a minute), and the whole suite (about four minutes).

TEST_LIMIT=${TEST_LIMIT:-100}
CLASS_LIMIT=${CLASS_LIMIT:-150}
SUITE_LIMIT=${SUITE_LIMIT:-540}
SUMMARY_ROWS=()

on_github() { [ "${GITHUB_ACTIONS:-}" = true ]; }

# `timeout`, where there is one (it is missing on some developers' systems).
with_timeout() {
    if command -v timeout >/dev/null; then timeout "$@"; else shift; "$@"; fi
}

# The escapes GitHub's toolkit applies to a workflow command's message, and
# to its properties (actions/toolkit, packages/core/src/command.ts).
escape_data() {
    local s=$1
    s=${s//%/%25}
    s=${s//$'\r'/%0D}
    s=${s//$'\n'/%0A}
    printf '%s' "$s"
}
escape_property() {
    local s
    s=$(escape_data "$1")
    s=${s//:/%3A}
    s=${s//,/%2C}
    printf '%s' "$s"
}

# annotate error|warning|notice <title> <message>: an annotation on GitHub, a line
# on stderr elsewhere.
annotate() {
    if on_github; then
        echo "::$1 title=$(escape_property "$2")::$(escape_data "$3")"
    else
        echo "$(printf %s "$1" | tr a-z A-Z): $2: $3" >&2
    fi
}

group() { if on_github; then echo "::group::$1"; else echo "== $1"; fi; }
endgroup() { if on_github; then echo "::endgroup::"; fi; }

# record <class> <result> <seconds>: a line now, a summary row at the end.
record() {
    SUMMARY_ROWS+=("| ${1#org.quitlock.} | $2 | $3 |")
    echo "-- ${1#org.quitlock.}: $2, $3 s"
}

# The job summary on GitHub: one row per class. Called on exit.
write_summary() {
    { on_github && [ -n "${GITHUB_STEP_SUMMARY:-}" ] && [ ${#SUMMARY_ROWS[@]} -gt 0 ]; } || return 0
    {
        echo "### Device tests, API ${API_LEVEL:-?}"
        echo
        echo "| Class | Result | Seconds |"
        echo "|---|---|---|"
        printf '%s\n' "${SUMMARY_ROWS[@]}"
    } >>"$GITHUB_STEP_SUMMARY"
}

# Why a class failed, from its `am instrument` output: each failing test
# and the first line of its error, at most five; or why there is no report.
why_failed() {
    local out
    out=$(tr -d '\r' <"$1")
    if grep -qE '^There (was|were) [0-9]+ failure' <<<"$out"; then
        awk '
            /^There (was|were) [0-9]+ failure/ { on = 1; next }
            on && /^[0-9]+\) / {
                name = $0; sub(/^[0-9]+\) /, "", name); sub(/\(.*/, "", name)
                if ((getline line) > 0) print name ": " substr(line, 1, 300)
                if (++n == 5) exit
            }' <<<"$out"
    elif grep -q 'shortMsg=' <<<"$out"; then
        grep -m 1 -o 'shortMsg=.*' <<<"$out"
    else
        echo "no report: it ran past ${CLASS_LIMIT} s, or the emulator stopped answering"
    fi
}

# What shows why a try failed, beside its output: the log, the device
# policy state and the screen. Nothing secret: test keys come from public
# labels, and the emulator has no accounts.
keep_evidence() {
    local base=$1
    adb logcat -d >"$base.logcat.txt" 2>&1 || true
    adb shell dumpsys device_policy >"$base.device_policy.txt" 2>&1 || true
    adb exec-out screencap -p >"$base.png" 2>/dev/null || true
}

# The emulator, not the app, is what failed: say so and stop at once, since
# every later class would fail for the same reason, slowly. The reports then
# lack the "finished" file, and CI starts over once on a new emulator
# (.github/workflows/device-tests.yml).
give_up() {
    annotate "$([ "${LAST_EMULATOR:-true}" = true ] && echo error || echo warning)" "Emulator" "$1"
    adb shell dumpsys connectivity >"$REPORTS/connectivity.txt" 2>&1 || true
    exit 1
}

# What arming needs: the Private DNS port of the filter the tests use,
# Cloudflare's for families, at either address. By address, since a class
# cut off while armed leaves a Private DNS host set, and names may not be
# looked up through it (platform facts, item 36).
# Run from the emulator's shell, and from this computer when that fails, to
# tell a broken emulator from a broken network.
FILTERS="1.1.1.3 1.0.0.3"
network_works() {
    local host
    for host in $FILTERS; do
        with_timeout 15 adb shell "nc -w 5 $host 853 </dev/null >/dev/null 2>&1 && echo reached" 2>/dev/null |
            grep -q reached && return 0
    done
    NETWORK_WHY="The emulator cannot reach the DNS filter ($FILTERS, port 853); $(from_here "$host")."
    return 1
}
from_here() {
    if with_timeout 10 bash -c "exec 3<>/dev/tcp/$1/853" 2>/dev/null; then
        echo "the computer it runs on can"
    else
        echo "nor can the computer it runs on"
    fi
}

# The emulator still answers adb.
emulator_answers() {
    with_timeout 60 adb wait-for-device >/dev/null 2>&1 && with_timeout 20 adb shell true >/dev/null 2>&1
}

# One try of a class, shown as it comes and kept in REPORTS. `am instrument`
# exits 0 even when tests fail, so its report is read. Not tee to
# /dev/stderr: that cannot be opened when it is a socket, as on GitHub's
# runners. Sets WHY when the try fails.
try_class() {
    local class=$1 base="$REPORTS/${1#org.quitlock.}.try$2" out
    adb logcat -c >/dev/null 2>&1 || true
    with_timeout "$CLASS_LIMIT" adb shell am instrument -w -e timeout_msec "${TEST_LIMIT}000" -e class "$class" "$RUNNER" | tee "$base.txt" || true
    out=$(tr -d '\r' <"$base.txt")
    grep -q '^OK (' <<<"$out" && return 0
    WHY=$(why_failed "$base.txt")
    keep_evidence "$base"
    return 1
}

# A test that turns adb off cannot report through adb: it is started
# detached and leaves one PASS or FAIL line in logcat.
try_detached() {
    local class=$1 base="$REPORTS/${1#org.quitlock.}.try$2" line
    adb logcat -c >/dev/null 2>&1 || true
    adb shell am instrument -e class "$class" "$RUNNER" >/dev/null
    sleep 12
    with_timeout 180 adb wait-for-device || true
    line=$(adb logcat -d -s QuitLockTest 2>/dev/null | grep -E 'QuitLockTest: (PASS|FAIL)' | tail -n 1 | tr -d '\r') || true
    echo "${line#*QuitLockTest: }" | tee "$base.txt"
    [[ $line == *'QuitLockTest: PASS'* ]] && return 0
    WHY=${line#*QuitLockTest: }
    [ -n "$WHY" ] || WHY="no PASS or FAIL line in logcat"
    keep_evidence "$base"
    return 1
}

# run_class <class> [tries] [try_class|try_detached]: run a class, once
# more if it fails (the owner's decision, 2026-12-16). Passing the second
# time is a pass with a "flaky" warning; failing twice is an error. With
# tries 1, no second try. Stops the whole run if the emulator or its network
# is gone, or time is up. A last try that failed for want of the DNS filter
# stops it too, even if the network is back: a new emulator tells an outage
# from a fault in the app, which fails there again.
run_class() {
    local class=$1 tries=${2:-2} how=${3:-try_class}
    local name=${1#org.quitlock.} start=$SECONDS first="" try
    [ "$SECONDS" -lt "$SUITE_LIMIT" ] || give_up "Out of time: $name and the rest were not run after $SECONDS s."
    for ((try = 1; try <= tries; try++)); do
        if [ "$try" -gt 1 ]; then group "$name, try $try"; else group "$name"; fi
        if "$how" "$class" "$try"; then
            endgroup
            if [ "$try" -gt 1 ]; then
                annotate warning "Flaky: $name" "Failed, then passed when run again. The first failure: $first"
                record "$class" "flaky: passed on try $try" $((SECONDS - start))
            else
                record "$class" passed $((SECONDS - start))
            fi
            return 0
        fi
        endgroup
        [ -n "$first" ] || first=$WHY
        if ! emulator_answers; then
            record "$class" "failed: the emulator stopped answering" $((SECONDS - start))
            give_up "The emulator stopped answering during $name, so the rest were not run. $WHY"
        fi
        if ! network_works; then
            record "$class" "failed: no network" $((SECONDS - start))
            give_up "$NETWORK_WHY The rest were not run. $name: $WHY"
        fi
        if [ "$try" -eq "$tries" ] && grep -qE 'DNS_NOT_SERVING|network did not go online' <<<"$WHY"; then
            record "$class" "failed: the DNS filter did not answer" $((SECONDS - start))
            give_up "The DNS filter did not answer during $name, though it does now. The rest were not run. $WHY"
        fi
    done
    if [ "$tries" -gt 1 ] && [ "$WHY" != "$first" ]; then
        annotate error "$name" "Failed on both tries. First: $first"$'\n'"Then: $WHY"
    else
        annotate error "$name" "$WHY"
    fi
    record "$class" failed $((SECONDS - start))
    return 1
}

# The app is device owner now. dumpsys, not `dpm list-owners`, which API 29
# does not have (platform facts); only the line after "Device Owner:" counts,
# since an active admin is listed too.
is_owner() {
    adb shell dumpsys device_policy 2>/dev/null |
        awk -v app="{$APP/" '/Device Owner:/ { getline; if (index($0, app)) found = 1 } END { exit !found }'
}

# Make the app device owner, up to three tries 15 s apart: on a fresh
# emulator Android once refused it for accounts that were gone on the next
# run (API 36 in CI, 2026-12-16). Lists users and accounts after a refusal.
set_owner() {
    local try
    is_owner && return 0
    for try in 1 2 3; do
        adb shell dpm set-device-owner "$ADMIN" && return 0
        echo "Refused, try $try of 3. Users and accounts on the emulator:" >&2
        adb shell pm list users >&2 || true
        adb shell dumpsys account 2>/dev/null | grep -E 'Accounts:|Account \{' >&2 || true
        [ "$try" -lt 3 ] && sleep 15
    done
    annotate error "Device owner" "The emulator would not make the app device owner; the log lists its users and accounts."
    return 1
}

# Booted is not ready: wait, up to two minutes, until the package manager
# answers.
wait_ready() {
    local until=$((SECONDS + 120))
    with_timeout 120 adb wait-for-device || true
    while [ "$SECONDS" -lt "$until" ]; do
        if [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ] &&
            adb shell pm path android >/dev/null 2>&1; then
            return 0
        fi
        sleep 2
    done
    annotate error "Emulator" "The emulator had not finished starting after two minutes."
    return 1
}

# The room Android gives an app's memory, in MB, as the process every app is
# copied from has it (a few times the limit itself); nothing if it cannot be
# read. As root, which the shell of an AOSP emulator can be.
app_memory() {
    local range try
    for try in 1 2 3; do
        range=$(adb shell 'su 0 grep "dalvik-main space" /proc/$(pidof -s zygote64)/maps' 2>/dev/null |
            tr -d '\r' | awk '{ split($1, a, "-"); if (!from) from = a[1]; to = a[2] } END { if (to) print "0x" to " - 0x" from }') || true
        if [ -n "$range" ]; then
            echo $(((range) >> 20))
            return 0
        fi
        sleep 1
    done
}

# On API 29 the emulator image starts that process a moment before it sets
# the memory limit. When the process reads the limit first, every app gets
# Android's fallback of 16 MB (room for 32), too little to hold an update,
# until the process starts again (platform facts, item 37).
fix_app_memory() {
    local room
    room=$(app_memory)
    { [ -n "$room" ] && [ "$room" -lt 64 ]; } || return 0
    annotate notice "Emulator" "It started with 16 MB of memory for each app; restarting Android's app processes."
    adb shell 'su 0 setprop sys.boot_completed 0; su 0 setprop ctl.restart zygote'
    wait_ready || give_up "The emulator did not come back after its app processes were restarted."
    room=$(app_memory)
    [ "${room:-0}" -ge 64 ] || give_up "The emulator still gives each app too little memory (room for ${room:-an unknown number of} MB)."
}
