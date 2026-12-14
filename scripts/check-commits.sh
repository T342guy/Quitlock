#!/usr/bin/env bash
# Checks that commit subjects follow Conventional Commits, as described in
# docs/src/dev/contributing.md, "Commits":
#
#   type(scope): what it does        for example: fix(gui): reconnect after a mode switch
#
#   scripts/check-commits.sh <range>          every commit in a git range, such as origin/main..HEAD
#   scripts/check-commits.sh --file <path>    one message; the commit-msg hook (scripts/hooks) uses this
#
# Commits from before the format was adopted (ancestors of ADOPTED) are not
# checked. Exits 1 and names each subject that does not fit.
set -euo pipefail

TYPES="feat|fix|docs|test|refactor|perf|build|ci|chore|style|revert"
SCOPES="app|core|cli|gui|desktop|protocol|docs|guide|scripts|ci|browsers|deps|release"
MAX_LENGTH=72
# The last commit before Conventional Commits.
ADOPTED=7df5b51

scope="($SCOPES)"
pattern="^($TYPES)(\\($scope(, ?$scope)*\\))?!?: [^ ]"

# Prints why a subject does not fit, or nothing when it does.
problem() {
    local subject=$1
    case $subject in
        "Merge "* | "Revert \""* | "fixup! "* | "squash! "* | "amend! "*) return ;;
    esac
    if ! [[ $subject =~ $pattern ]]; then
        echo "not 'type(scope): summary'; types: ${TYPES//|/, }; scopes: ${SCOPES//|/, }"
    elif (( ${#subject} > MAX_LENGTH )); then
        echo "longer than $MAX_LENGTH characters (${#subject})"
    fi
}

failures=0
report() {
    local where=$1 subject=$2 why
    why=$(problem "$subject")
    [ -z "$why" ] && return
    echo "$where: \"$subject\": $why" >&2
    failures=$((failures + 1))
}

case ${1:-} in
    --file)
        [ -n "${2:-}" ] || { echo "usage: $0 --file <message file>" >&2; exit 2; }
        # The first line that is neither blank nor a comment is the subject.
        subject=$(grep -v -e '^#' -e '^[[:space:]]*$' "$2" | head -n 1 || true)
        report "commit message" "$subject"
        ;;
    "" | -h | --help)
        sed -n '2,12p' "$0" | sed 's/^# \{0,1\}//'
        exit 2
        ;;
    *)
        exclude=()
        git cat-file -e "$ADOPTED^{commit}" 2>/dev/null && exclude=("^$ADOPTED")
        while IFS=$'\t' read -r hash subject; do
            report "$hash" "$subject"
        done < <(git log --no-merges --format='%h%x09%s' "$1" "${exclude[@]}")
        ;;
esac

if (( failures > 0 )); then
    echo "See docs/src/dev/contributing.md, \"Commits\". To reword the last commit: git commit --amend" >&2
    exit 1
fi
