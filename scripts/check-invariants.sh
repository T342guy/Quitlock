#!/usr/bin/env bash
# Mechanical checks for rules in docs/src/design/invariants.md that a grep can enforce.
# Run from anywhere. Run it after a build as well, so merged manifests
# (which include permissions pulled in by dependencies) are covered too.
set -euo pipefail
cd "$(dirname "$0")/.."

fail=0

# docs/src/design/invariants.md, "No third-party services": the app's own code
# uses the network in two files only, each an owner decision: CircleTransport.kt
# and WifiListener.kt. INTERNET is also there for one platform call. It may
# read whether the network works (ACCESS_NETWORK_STATE, an owner decision of
# 2026-12-20), in one file. These guards keep it that way.
#
# (a) The permissions in every manifest, source or merged, are exactly the
#     expected ones.
allowed='android.permission.INTERNET android.permission.ACCESS_NETWORK_STATE android.permission.REQUEST_DELETE_PACKAGES android.permission.RECEIVE_BOOT_COMPLETED android.permission.QUERY_ALL_PACKAGES android.permission.FOREGROUND_SERVICE android.permission.FOREGROUND_SERVICE_SPECIAL_USE android.permission.REQUEST_IGNORE_BATTERY_OPTIMIZATIONS android.permission.POST_NOTIFICATIONS android.permission.ACCESS_LOCAL_NETWORK android.permission.USE_BIOMETRIC'
while IFS= read -r manifest; do
    for permission in $(tr '\n' ' ' < "$manifest" | grep -o 'uses-permission[^>]*android:name="[^"]*"' | sed 's/.*android:name="//; s/"$//' | grep -v 'DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION$'); do
        case " $allowed " in
            *" $permission "*) ;;
            *) echo "FAIL: unexpected permission $permission in $manifest"; fail=1 ;;
        esac
    done
done < <(find android -name AndroidManifest.xml -not -path '*/androidTest/*' -not -path '*/intermediates/*androidTest*' -not -path '*AndroidTest*')

# (b) No networking code in the app or its libraries (android/core and
#     android/circle), with two exceptions (docs/src/dev/decisions.md).
#     CircleTransport.kt sends messages to the server of a group the holder of
#     the phone joined (owner, 2026-12-24). Nothing but Circle.kt may use it.
#     WifiListener.kt accepts a computer's connection on the local network
#     (owner, 2026-12-18), and is held to that below. ServerAddress.kt may use java.net.URI, which only takes an
#     address apart. android.net.LocalSocket
#     (the session socket, reachable only through adb) and the settings and Uri
#     classes are the only android.net names allowed, besides the three that
#     read network state, imported in NetworkState.kt alone.
network_state='android/app/src/main/kotlin/org/quitlock/NetworkState.kt'
circle_transport='android/app/src/main/kotlin/org/quitlock/CircleTransport.kt'
wifi_listener='android/app/src/main/kotlin/org/quitlock/WifiListener.kt'
server_address='android/circle/src/main/kotlin/org/quitlock/circle/protocol/ServerAddress.kt'
if hits=$(grep -rnE 'java\.net\.|javax\.net\.|java\.nio\.channels\.(Socket|Datagram|ServerSocket)|okhttp|HttpURLConnection|URLConnection|android\.webkit|android\.net\.(http|ConnectivityManager|Network|wifi|VpnService|DnsResolver|TrafficStats)|WebView|DownloadManager' \
        android/app/src/main android/app/src/debug android/app/src/release \
        android/core/src/main android/circle/src/main 2>/dev/null \
        | grep -vE "^$network_state:[0-9]+:import android\.net\.(ConnectivityManager|Network|NetworkCapabilities)\$" \
        | grep -vF "$circle_transport:" \
        | grep -vE "^$wifi_listener:[0-9]+:import java\.net\.(DatagramPacket|DatagramSocket|Inet4Address|InetAddress|InetSocketAddress|NetworkInterface|ServerSocket|Socket)\$" \
        | grep -vE "^$server_address:[0-9]+:import java\.net\.(URI|URISyntaxException)\$"); then
    echo "FAIL: networking code found in the app:"
    echo "$hits" | sed 's/^/  /'
    fail=1
fi
#     Nor a call that opens a connection, looks a name up or asks Android to
#     test the network, which need no import to reach through a Network or
#     ConnectivityManager object.
if hits=$(grep -rnE '\b(openConnection|socketFactory|getSocketFactory|bindSocket|getAllByName|getByName|bindProcessToNetwork|setProcessDefaultNetwork|requestNetwork|reportNetworkConnectivity|reportBadNetwork|requestRouteToHost|startUsingNetworkFeature|requestBandwidthUpdate)\b' \
        android/app/src/main android/app/src/debug android/app/src/release \
        android/core/src/main android/circle/src/main 2>/dev/null \
        | grep -vF "$circle_transport:"); then
    echo "FAIL: a call that uses the network, in the app (only CircleTransport.kt may):"
    echo "$hits" | sed 's/^/  /'
    fail=1
fi
if hits=$(grep -rnE '\bCircleTransport\(' android/app/src/main android/app/src/debug android/app/src/release 2>/dev/null \
        | grep -vE '^android/app/src/main/kotlin/org/quitlock/(Circle|CircleTransport)\.kt:'); then
    echo "FAIL: only Circle.kt may open connections through CircleTransport:"
    echo "$hits" | sed 's/^/  /'
    fail=1
fi

#     The Wi-Fi listener opens no connection, and listens for connections on
#     one address at a time, never on all of them, which would include mobile
#     data. Only the socket for probes is bound to all, since Linux gives
#     broadcasts to no other, and it sends nothing but the one kind of reply.
if hits=$(grep -nE '\bSocket\(|\b(connect|openStream|createSocket)\(|SocketFactory|ServerSocket\([^)]|\bInetSocketAddress\([^,()]*\)' "$wifi_listener" \
        | grep -vE '^[0-9]+: +DatagramSocket\(InetSocketAddress\(WIFI_PORT\)\)'); then
    echo "FAIL: WifiListener.kt may only accept connections, on one address at a time:"
    echo "$hits" | sed 's/^/  /'
    fail=1
fi
if [ "$(grep -c '\.send(' "$wifi_listener")" != 1 ]; then
    echo "FAIL: WifiListener.kt may send one kind of packet, the reply to a probe"
    fail=1
fi
if hits=$(grep -rnE '\bWifiListener\(' android/app/src/main android/app/src/debug android/app/src/release 2>/dev/null \
        | grep -vE '^android/app/src/main/kotlin/org/quitlock/(Links|WifiListener)\.kt:'); then
    echo "FAIL: only Links.kt may listen on Wi-Fi:"
    echo "$hits" | sed 's/^/  /'
    fail=1
fi
#     QuitLock asks the user for the local network, and never grants it to
#     itself ("No stealth"; owner, 2026-12-19).
if hits=$(grep -rnE 'setPermissionGrantState|setPermissionPolicy|grantRuntimePermission' android/app/src/main android/app/src/debug android/app/src/release 2>/dev/null); then
    echo "FAIL: the app must not grant itself permissions:"
    echo "$hits" | sed 's/^/  /'
    fail=1
fi

# (c) One exception, for dev builds only (an owner decision of 2026-12-14):
#     the live log stream (LogStream) sends the log to a developer's computer
#     with tracemark-otlp. The networking is in that library, so grep (b)
#     cannot see it; these checks keep it to the debug build. The release
#     APK's dex is checked for it further down.
while IFS= read -r line; do
    case "$line" in
        *:*debugImplementation*) ;;
        *) echo "FAIL: tracemark-otlp must be debugImplementation only: $line"; fail=1 ;;
    esac
done < <(grep -rn --include='*.gradle.kts' 'tracemark-otlp' android | grep -v '^[^:]*:[0-9]*: *//' || true)
if grep -q 'tracemark-otlp' android/core/build.gradle.kts android/circle/build.gradle.kts; then
    echo "FAIL: tracemark-otlp must not be a dependency of android/core or android/circle"
    fail=1
fi

# (d) Every library the app is built from has a checksum Gradle checks
#     (android/gradle/verification-metadata.xml, docs/src/dev/building.md),
#     so a library swapped on its way from JitPack or Maven Central fails the
#     build. Test-only dependencies are left out: they never ship.
while read -r coords; do
    IFS=: read -r group name version <<<"$coords"
    if ! grep -qF "<component group=\"$group\" name=\"$name\" version=\"$version\">" android/gradle/verification-metadata.xml; then
        echo "FAIL: $coords has no checksum in android/gradle/verification-metadata.xml (docs/src/dev/building.md, \"Dependencies\")"
        fail=1
    fi
done < <(grep -hoE '^\s*(implementation|api|runtimeOnly|debugImplementation|releaseImplementation)\("[^":]+:[^":]+:[^"]+"\)' \
    android/app/build.gradle.kts android/core/build.gradle.kts android/circle/build.gradle.kts | sed -E 's/.*\("([^"]+)"\)/\1/' | sort -u)
if hits=$(grep -rnE 'tracemark\.otlp|LogStream\b' android/app/src/main android/app/src/release android/core/src/main android/circle/src/main 2>/dev/null); then
    echo "FAIL: the log stream must stay in the debug source set:"
    echo "$hits" | sed 's/^/  /'
    fail=1
fi
if grep -qE 'networkSecurityConfig|usesCleartextTraffic' android/app/src/main/AndroidManifest.xml; then
    echo "FAIL: cleartext traffic may be allowed only in the debug manifest"
    fail=1
fi

# No keys or keystores in the repository (docs/src/dev/contributing.md, "Rules").
if hits=$(git ls-files | grep -E '\.(jks|keystore|p12|pem|qlkey)$|(^|/)keystore\.properties$|(^|/)tester-code\.txt$'); then
    echo "FAIL: key material is tracked by git:"
    echo "$hits" | sed 's/^/  /'
    fail=1
fi

# docs/src/design/invariants.md, "No instant removal in release builds":
# instant removal and the developer tools live only in the debug source set. Each stub must stay a stub: a null hook, no code.
# (Tester mode is a dev-build switch, so it needs no source set of its own.)
for stub_of in release:DevRemoval release:DevTools; do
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

# docs/src/design/invariants.md, "No stealth": the app icon is one of two
# launcher entries, exactly one of them on when installed, and only AppIcon.kt
# turns entries on and off, which never leaves none.
if ! python3 -I - android/app/src/main/AndroidManifest.xml <<'PY'
import sys
import xml.etree.ElementTree as ET

android = "{http://schemas.android.com/apk/res/android}"
app = ET.parse(sys.argv[1]).getroot().find("application")
entries = {
    part.get(android + "name"): part.get(android + "enabled", "true")
    for part in [*app.iter("activity"), *app.iter("activity-alias")]
    if any(c.get(android + "name") == "android.intent.category.LAUNCHER" for c in part.iter("category"))
}
expected = {"org.quitlock.PadlockIcon": "true", "org.quitlock.StopSignIcon": "false"}
if entries != expected:
    sys.exit(f"FAIL: the launcher entries should be {expected}, and are {entries}")
PY
then
    fail=1
fi
if hits=$(grep -rnE 'setComponentEnabledSetting|setApplicationEnabledSetting' android/app/src/main android/app/src/debug android/app/src/release \
        | grep -v '^android/app/src/main/kotlin/org/quitlock/AppIcon\.kt:'); then
    echo "FAIL: only AppIcon.kt may turn the app's parts on or off:"
    echo "$hits" | sed 's/^/  /'
    fail=1
fi

# If a release APK has been built, its code must not contain the debug
# implementations (an anonymous class inside each hook object), instant
# removal, the tools screen, or the live log stream and its library.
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
    dex_has "$apk" 'DevRemoval\$|DevTools\$|DevToolsActivity|InstantRemoval|LogStream|tracemark/otlp' || found=$?
    case $found in
        0) echo "FAIL: $apk contains dev-only code"; fail=1 ;;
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

# The services the settings offer to block: the phone's and the desktop's
# tables must name the same apps and sites (docs/src/guide/content-in-apps.md).
services_kt=$(tr '\n' ' ' < android/core/src/main/kotlin/org/quitlock/core/Services.kt |
    grep -oE 'Service\( *"[^"]+", *setOf\([^)]*\), *setOf\([^)]*\)' |
    sed -E 's/^Service\( *//' | grep -oE '"[^"]+"')
services_rs=$(tr '\n' ' ' < desktop/core/src/services.rs |
    grep -oE '\bs\( *"[^"]+", *&\[[^]]*\], *&\[[^]]*\]' |
    sed -E 's/^s\( *//' | grep -oE '"[^"]+"')
if [ -z "$services_kt" ] || [ "$services_kt" != "$services_rs" ]; then
    echo "FAIL: the service tables in Services.kt and services.rs differ:"
    diff <(echo "$services_kt") <(echo "$services_rs") | sed 's/^/  /' || true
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
