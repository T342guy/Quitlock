#!/usr/bin/env bash
# Mechanical checks for rules in QUITLOCK_SPEC.md that a grep can enforce.
# Run from anywhere. Run it after a build as well, so merged manifests
# (which include permissions pulled in by dependencies) are covered too.
set -euo pipefail
cd "$(dirname "$0")/.."

fail=0

# Invariant 4: the Android app must not request INTERNET, in any manifest,
# source or merged.
if hits=$(grep -rl --include=AndroidManifest.xml 'android\.permission\.INTERNET' android/); then
    echo "FAIL: INTERNET permission found in:"
    echo "$hits" | sed 's/^/  /'
    fail=1
fi

# Section 0: no keys or keystores in the repository.
if hits=$(git ls-files | grep -E '\.(jks|keystore|p12|pem|qlkey)$|(^|/)keystore\.properties$'); then
    echo "FAIL: key material is tracked by git:"
    echo "$hits" | sed 's/^/  /'
    fail=1
fi

# Invariant 5: instant-removal code lives only in the debug source set.
# The release stub must stay a stub with nothing but the AVAILABLE flag.
stub=android/app/src/release/kotlin/org/quitlock/app/DevRemoval.kt
if [ -f "$stub" ] && grep -q 'fun ' "$stub"; then
    echo "FAIL: $stub contains code; the release stub must have no functions"
    fail=1
fi
if [ -e android/app/src/main/kotlin/org/quitlock/app/DevRemoval.kt ]; then
    echo "FAIL: DevRemoval must not exist in the main source set"
    fail=1
fi

# If a release APK has been built, its code must not contain the debug
# implementation (an anonymous class inside DevRemoval).
for apk in android/app/build/outputs/apk/release/*.apk; do
    [ -f "$apk" ] || continue
    if unzip -p "$apk" 'classes*.dex' | grep -a -q 'DevRemoval\$'; then
        echo "FAIL: $apk contains dev removal code"
        fail=1
    fi
done

if [ "$fail" -eq 0 ]; then
    echo "Invariant checks passed."
fi
exit "$fail"
