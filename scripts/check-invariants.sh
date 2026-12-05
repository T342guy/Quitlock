#!/usr/bin/env bash
# Mechanical checks for rules in docs/src/design/invariants.md that a grep can enforce.
# Run from anywhere. Run it after a build as well, so merged manifests
# (which include permissions pulled in by dependencies) are covered too.
set -euo pipefail
cd "$(dirname "$0")/.."

fail=0

# Invariant 4 (as amended): the app holds INTERNET for one platform call
# only. Two mechanical guards stand in for the old "no INTERNET" rule.
#
# (a) The permissions in every manifest, source or merged, are exactly the
#     expected ones.
allowed='android.permission.INTERNET android.permission.REQUEST_DELETE_PACKAGES android.permission.RECEIVE_BOOT_COMPLETED android.permission.QUERY_ALL_PACKAGES android.permission.FOREGROUND_SERVICE android.permission.FOREGROUND_SERVICE_SPECIAL_USE android.permission.REQUEST_IGNORE_BATTERY_OPTIMIZATIONS'
while IFS= read -r manifest; do
    for permission in $(tr '\n' ' ' < "$manifest" | grep -o 'uses-permission[^>]*android:name="[^"]*"' | sed 's/.*android:name="//; s/"$//' | grep -v 'DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION$'); do
        case " $allowed " in
            *" $permission "*) ;;
            *) echo "FAIL: unexpected permission $permission in $manifest"; fail=1 ;;
        esac
    done
done < <(find android -name AndroidManifest.xml -not -path '*/androidTest/*' -not -path '*/intermediates/*androidTest*' -not -path '*AndroidTest*')

# (b) No networking code in the app or its core library. android.net.LocalSocket
#     (the session socket, reachable only through adb) and the settings and Uri
#     classes are the only android.net names allowed.
if hits=$(grep -rnE 'java\.net\.|javax\.net\.|java\.nio\.channels\.(Socket|Datagram|ServerSocket)|okhttp|HttpURLConnection|URLConnection|android\.webkit|android\.net\.(http|ConnectivityManager|Network|wifi|VpnService|DnsResolver|TrafficStats)|WebView|DownloadManager' \
        android/app/src/main android/app/src/debug android/app/src/release android/app/src/qa \
        android/app/src/noOverride android/app/src/instantRemoval android/core/src/main 2>/dev/null); then
    echo "FAIL: networking code found in the app:"
    echo "$hits" | sed 's/^/  /'
    fail=1
fi

# Section 0: no keys or keystores in the repository.
if hits=$(git ls-files | grep -E '\.(jks|keystore|p12|pem|qlkey)$|(^|/)keystore\.properties$|(^|/)tester-code\.txt$'); then
    echo "FAIL: key material is tracked by git:"
    echo "$hits" | sed 's/^/  /'
    fail=1
fi

# Invariant 5: instant removal and the developer tools live only in the
# debug source set, and the tester override only in the tester build's
# (src/qa). Each stub must stay a stub: a null hook, no code.
for stub_of in release:DevRemoval release:DevTools noOverride:TesterOverride; do
    set_dir=${stub_of%%:*} name=${stub_of##*:}
    stub=android/app/src/$set_dir/kotlin/org/quitlock/$name.kt
    if [ ! -f "$stub" ]; then
        echo "FAIL: $stub is missing"
        fail=1
    elif grep -q 'fun ' "$stub"; then
        echo "FAIL: $stub contains code; a stub must have no functions"
        fail=1
    fi
    if [ -e "android/app/src/main/kotlin/org/quitlock/$name.kt" ]; then
        echo "FAIL: $name must not exist in the main source set"
        fail=1
    fi
done
if [ -e android/app/src/main/kotlin/org/quitlock/InstantRemoval.kt ]; then
    echo "FAIL: InstantRemoval must not exist in the main source set"
    fail=1
fi
if grep -q 'DevToolsActivity' android/app/src/main/AndroidManifest.xml; then
    echo "FAIL: DevToolsActivity must be declared only in the debug manifest"
    fail=1
fi

# If a release APK has been built, its code must not contain the debug or
# tester implementations (an anonymous class inside each hook object), the
# removal they share, or the tools screen. A tester APK carries its own
# override and the removal, but never the debug build's hooks or tools.
# The dex is read whole before it is searched: with pipefail, `unzip | grep
# -q` fails on SIGPIPE after a match, which would hide the very match.
dex_has() {
    local code
    code=$(unzip -p "$1" 'classes*.dex' | tr -c '[:print:]' '\n') || return 2
    grep -q -E "$2" <<<"$code"
}
for apk in android/app/build/outputs/apk/release/*.apk; do
    [ -f "$apk" ] || continue
    found=0
    dex_has "$apk" 'DevRemoval\$|DevTools\$|DevToolsActivity|TesterOverride\$|InstantRemoval' || found=$?
    case $found in
        0) echo "FAIL: $apk contains dev-only code"; fail=1 ;;
        1) ;;
        *) echo "FAIL: could not read the code in $apk"; fail=1 ;;
    esac
done
for apk in android/app/build/outputs/apk/qa/*.apk; do
    [ -f "$apk" ] || continue
    found=0
    dex_has "$apk" 'DevRemoval\$|DevTools\$|DevToolsActivity' || found=$?
    case $found in
        0) echo "FAIL: $apk (tester build) contains debug-only code"; fail=1 ;;
        1) ;;
        *) echo "FAIL: could not read the code in $apk"; fail=1 ;;
    esac
done

# The desktop library does the work and the programs talk to people
# (docs/src/dev/repository.md): quitlock-core depends on no terminal or
# window library, and never prints or reads the terminal itself.
if hits=$(grep -nE '^(clap|ratatui|crossterm|rpassword|eframe|egui|winit)\b' desktop/core/Cargo.toml); then
    echo "FAIL: desktop/core depends on a terminal or window library:"
    echo "$hits" | sed 's/^/  /'
    fail=1
fi
if hits=$(grep -rnE '\b(e?println!|e?print!|dbg!)|io::(stdin|stdout|stderr)\(' desktop/core/src); then
    echo "FAIL: desktop/core uses the terminal; leave that to the programs:"
    echo "$hits" | sed 's/^/  /'
    fail=1
fi

# The phone's browser table and the desktop's copy (used for warnings) name
# the same packages with the same support level (docs/src/guide/browsers.md).
browsers_kt=$(tr '\n' ' ' < android/core/src/main/kotlin/org/quitlock/core/Browsers.kt |
    grep -oE 'Browser\("[^"]+", *"[^"]*", *Support\.[A-Z]+' |
    sed -E 's/Browser\("([^"]+)".*Support\.([A-Z]+)/\1 \2/' | tr 'A-Z' 'a-z' | sort)
browsers_rs=$(tr '\n' ' ' < desktop/core/src/browsers.rs |
    grep -oE '(b\( *"[^"]+", *"[^"]*", *Support::[A-Za-z]+|unsupported\( *"[^"]+")' |
    sed -E 's/^b\( *"([^"]+)".*Support::([A-Za-z]+)/\1 \2/; s/^unsupported\( *"([^"]+)"/\1 unsupported/' |
    tr 'A-Z' 'a-z' | sort)
if [ -z "$browsers_kt" ] || [ "$browsers_kt" != "$browsers_rs" ]; then
    echo "FAIL: the browser tables in Browsers.kt and browsers.rs differ:"
    diff <(echo "$browsers_kt") <(echo "$browsers_rs") | sed 's/^/  /' || true
    fail=1
fi

# Dependencies: advisories, licences, banned crates and sources
# (desktop/deny.toml). CI always runs this; locally it needs cargo-deny.
if command -v cargo-deny >/dev/null 2>&1; then
    if ! (cd desktop && cargo deny --log-level error check >/dev/null 2>&1); then
        echo "FAIL: cargo deny check found a problem; run it in desktop/ for details"
        fail=1
    fi
else
    echo "note: cargo-deny is not installed (cargo install --locked cargo-deny); CI checks dependencies"
fi

if [ "$fail" -eq 0 ]; then
    echo "Invariant checks passed."
fi
exit "$fail"
