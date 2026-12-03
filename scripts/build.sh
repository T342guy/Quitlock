#!/usr/bin/env bash
# Build the CLI, the desktop app, the Android app, or all of them, and
# collect the results in dist/.
#
#   scripts/build.sh                  CLI, desktop app and dev APK
#   scripts/build.sh cli              CLI only
#   scripts/build.sh gui              desktop app only
#   scripts/build.sh apk              dev APK only
#   scripts/build.sh apk --release    release APK, unsigned
#   scripts/build.sh apk --tester     tester APK: a release with an override code
#   scripts/build.sh all --release    CLI, desktop app and unsigned release APK
#
# Options:
#   --release            build the release APK instead of the dev APK. It is
#                        left unsigned: the release key exists only in CI
#                        (docs/src/dev/building.md), so this is for checking
#                        that the release variant builds, not for installing.
#   --tester             build the tester APK instead: it behaves as a release,
#                        is signed with the local debug key, and can be removed
#                        at once with the code in android/tester-code.txt
#                        (made on the first tester build; keep it).
#   --version-code N     override the APK versionCode (default from build.gradle.kts)
#   --version-name X     override the APK versionName
#   --target TRIPLE      build the CLI and desktop app for another Rust target,
#                        for example x86_64-pc-windows-gnu (the toolchain must
#                        be installed)
#
# Needs: cargo for the CLI and the desktop app; a JDK and the Android SDK for the APK. The SDK is
# found through ANDROID_HOME, ANDROID_SDK_ROOT, android/local.properties or
# ~/Android/Sdk, in that order.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DIST="$ROOT/dist"

what=all
release=false
tester=false
version_code=""
version_name=""
target=""

usage() { awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; }
die() { echo "build: $*" >&2; exit 1; }

while [ $# -gt 0 ]; do
    case "$1" in
        cli|gui|apk|all) what="$1" ;;
        --release) release=true ;;
        --tester) tester=true ;;
        --version-code) shift; version_code="${1:?--version-code needs a number}" ;;
        --version-name) shift; version_name="${1:?--version-name needs a value}" ;;
        --target) shift; target="${1:?--target needs a Rust target triple}" ;;
        -h|--help) usage; exit 0 ;;
        *) usage >&2; die "unknown argument: $1" ;;
    esac
    shift
done

$release && $tester && die "choose --release or --tester, not both"

if [ -n "$version_code" ] && ! [[ "$version_code" =~ ^[1-9][0-9]{0,8}$ ]]; then
    die "--version-code must be a positive whole number"
fi

mkdir -p "$DIST"
built=()

# build_rust PACKAGE LABEL: build one of the desktop programs into dist/.
build_rust() {
    local package="$1" label="$2"
    command -v cargo >/dev/null || die "cargo not found; install Rust from https://rustup.rs"
    echo "==> $label"
    # --locked, as CI and scripts/verify-release.sh build: the lockfile is
    # what makes a local build match a release.
    local args=(build --release --locked --manifest-path "$ROOT/desktop/Cargo.toml" -p "$package")
    local out="$ROOT/desktop/target/release"
    if [ -n "$target" ]; then
        args+=(--target "$target")
        out="$ROOT/desktop/target/$target/release"
    fi
    if ! cargo "${args[@]}"; then
        # The usual cause: Cargo.toml changed (a version bump, a dependency)
        # and Cargo.lock was not updated with it.
        if ! cargo metadata --locked --format-version 1 --manifest-path "$ROOT/desktop/Cargo.toml" >/dev/null 2>&1; then
            die "desktop/Cargo.lock is out of date with the Cargo.toml files. Run
       cargo update --workspace --manifest-path desktop/Cargo.toml
     then commit desktop/Cargo.lock with the change to Cargo.toml (CI builds with --locked too)."
        fi
        die "the $label did not build"
    fi
    local exe="$package"
    [ -f "$out/$package.exe" ] && exe="$package.exe"
    local name="$exe"
    [ -n "$target" ] && name="$package-$target${exe#"$package"}"
    cp "$out/$exe" "$DIST/$name"
    built+=("$name")
}

build_cli() { build_rust quitlock CLI; }
build_gui() { build_rust quitlock-gui "desktop app"; }

find_sdk() {
    if [ -n "${ANDROID_HOME:-}" ]; then return; fi
    if [ -n "${ANDROID_SDK_ROOT:-}" ]; then ANDROID_HOME="$ANDROID_SDK_ROOT"; return; fi
    local props="$ROOT/android/local.properties"
    if [ -f "$props" ] && grep -q '^sdk.dir=' "$props"; then
        ANDROID_HOME="$(sed -n 's/^sdk.dir=//p' "$props")"
        return
    fi
    if [ -d "$HOME/Android/Sdk" ]; then ANDROID_HOME="$HOME/Android/Sdk"; return; fi
    die "Android SDK not found; set ANDROID_HOME"
}

build_apk() {
    command -v java >/dev/null || [ -n "${JAVA_HOME:-}" ] || die "no JDK found; install JDK 17 or later"
    find_sdk
    export ANDROID_HOME
    local variant=Debug dir=debug file=app-debug.apk name=quitlock-dev.apk
    if $release; then
        variant=Release dir=release file=app-release-unsigned.apk name=quitlock-release-unsigned.apk
    elif $tester; then
        # Build type "qa": Gradle refuses build type names starting with "test".
        variant=Qa dir=qa file=app-qa.apk name=quitlock-tester.apk
    fi
    echo "==> APK ($dir)"
    local args=(--quiet ":app:assemble$variant")
    [ -n "$version_code" ] && args+=("-Pquitlock.versionCode=$version_code")
    [ -n "$version_name" ] && args+=("-Pquitlock.versionName=$version_name")
    (cd "$ROOT/android" && ./gradlew "${args[@]}")
    cp "$ROOT/android/app/build/outputs/apk/$dir/$file" "$DIST/$name"
    built+=("$name")
}

case "$what" in
    cli) build_cli ;;
    gui) build_gui ;;
    apk) build_apk ;;
    all) build_cli; build_gui; build_apk ;;
esac

# Checksums for everything in dist/, not only this run, so the file always
# matches the directory.
(
    cd "$DIST"
    shopt -s nullglob
    files=(quitlock*)
    if command -v sha256sum >/dev/null; then sha256sum "${files[@]}"; else shasum -a 256 "${files[@]}"; fi
) > "$DIST/SHA256SUMS.tmp"
mv "$DIST/SHA256SUMS.tmp" "$DIST/SHA256SUMS"

echo
echo "Built into dist/:"
for f in "${built[@]}"; do echo "  $f"; done
echo "  SHA256SUMS"
if $release && { [ "$what" = apk ] || [ "$what" = all ]; }; then
    echo
    echo "The release APK is unsigned and cannot be installed. Signed releases come from CI."
fi
if $tester && { [ "$what" = apk ] || [ "$what" = all ]; }; then
    echo
    echo "The tester APK's override code is in android/tester-code.txt. Keep it: without it,"
    echo "an armed tester build can only be removed by an exit or a factory reset."
fi
