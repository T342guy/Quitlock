#!/usr/bin/env bash
# Check that published release files match this source tree.
#
#   git checkout v1.2.3
#   scripts/verify-release.sh <downloaded quitlock-1.2.3.apk> [<quitlock-1.2.3-linux-x86_64>]
#
# The APK: builds the unsigned release APK at the same version and compares
# every file inside it with the published one. Only the signature differs,
# and it lives outside the files (APK Signature Scheme v2 and v3), so any
# difference is a real one. Also prints the certificate the APK is signed
# with, to compare with the hash in the release notes and docs/src/dev/releasing.md.
#
# The Linux CLI, if given: builds it the way the release workflow does (same
# Rust version, target and path remapping, with the certificate hash read
# from the APK compiled in) and compares the SHA-256 of the two binaries.
# Needs the musl target: rustup target add x86_64-unknown-linux-musl, and
# musl-gcc (the musl-tools package on Debian and Ubuntu).
#
# The Windows CLI is not checked here.
#
# Needs: the JDK that release was built with (docs/src/dev/releasing.md,
# "Checking a release") and the Android SDK (found as in scripts/build.sh), unzip.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
die() { echo "verify-release: $*" >&2; exit 1; }

[ $# -ge 1 ] && [ $# -le 2 ] || die "usage: scripts/verify-release.sh <apk> [<linux cli>]"
published_apk="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
published_cli=""
[ $# -eq 2 ] && published_cli="$(cd "$(dirname "$2")" && pwd)/$(basename "$2")"
[ -f "$published_apk" ] || die "no such file: $1"
# Before the long builds, not after them.
[ -z "$published_cli" ] || [ -f "$published_cli" ] || die "no such file: $2"

# As scripts/build.sh finds it.
if [ -z "${ANDROID_HOME:-}" ]; then
    props="$ROOT/android/local.properties"
    if [ -n "${ANDROID_SDK_ROOT:-}" ]; then ANDROID_HOME="$ANDROID_SDK_ROOT"
    elif [ -f "$props" ] && grep -q '^sdk.dir=' "$props"; then ANDROID_HOME="$(sed -n 's/^sdk.dir=//p' "$props")"
    elif [ -d "$HOME/Android/Sdk" ]; then ANDROID_HOME="$HOME/Android/Sdk"
    else die "Android SDK not found; set ANDROID_HOME"; fi
fi
export ANDROID_HOME
bt="$ANDROID_HOME/build-tools/$(ls "$ANDROID_HOME/build-tools" | sort -V | tail -1)"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# The version the release was built with.
# Read whole, then cut: with pipefail, `aapt2 ... | head -1` fails on SIGPIPE.
badging=$("$bt/aapt2" dump badging "$published_apk")
badging=$(sed -n 1p <<<"$badging")
code=$(echo "$badging" | sed -n "s/.* versionCode='\([0-9]*\)'.*/\1/p")
name=$(echo "$badging" | sed -n "s/.* versionName='\([^']*\)'.*/\1/p")
[ -n "$code" ] && [ -n "$name" ] || die "cannot read the version from $1"
echo "Published APK: version $name (code $code)"

cert=$("$bt/apksigner" verify --min-sdk-version 29 --print-certs "$published_apk" 2>/dev/null \
    | sed -n 's/.*certificate SHA-256 digest: //p' | sort -u)
[ -n "$cert" ] && [ "$(echo "$cert" | wc -l)" = 1 ] || die "the APK's signature does not verify, or it has more than one signer"
echo "Signed with certificate SHA-256: $cert"

echo
echo "==> Building the release APK from this source"
(cd "$ROOT/android" && ./gradlew --quiet :app:assembleRelease \
    -Pquitlock.versionCode="$code" -Pquitlock.versionName="$name")
mkdir "$work/published" "$work/built"
unzip -q "$published_apk" -d "$work/published"
unzip -q "$ROOT/android/app/build/outputs/apk/release/app-release-unsigned.apk" -d "$work/built"
if diff -r "$work/published" "$work/built" >"$work/apk.diff"; then
    echo "APK: every file matches this source."
    apk_ok=true
else
    echo "APK: DIFFERS from this source:"
    sed 's/^/  /' "$work/apk.diff" | head -40
    apk_ok=false
fi

cli_ok=true
if [ -n "$published_cli" ]; then
    echo
    echo "==> Building the Linux CLI from this source"
    version=$(sed -n 's/^ *RUST_VERSION: *"\(.*\)"/\1/p' "$ROOT/.github/workflows/release.yml")
    target=x86_64-unknown-linux-musl
    # A copy at a fixed-length temporary path, remapped the way CI does.
    src="$work/src"
    mkdir "$src"
    (cd "$ROOT" && git archive HEAD desktop protocol) | tar -x -C "$src"
    sysroot=$(rustup run "$version" rustc --print sysroot) || die "Rust $version is not installed: rustup toolchain install $version --target $target"
    export RUSTFLAGS="--remap-path-prefix=$src=/quitlock --remap-path-prefix=$sysroot=/rust --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
    export SOURCE_DATE_EPOCH="$(git -C "$ROOT" log -1 --format=%ct)"
    export QUITLOCK_RELEASE_CERT_SHA256="$cert"
    (cd "$src/desktop" && cargo "+$version" build --quiet --release --locked -p quitlock --target "$target")
    built=$(sha256sum "$src/desktop/target/$target/release/quitlock" | cut -d' ' -f1)
    theirs=$(sha256sum "$published_cli" | cut -d' ' -f1)
    if [ "$built" = "$theirs" ]; then
        echo "CLI: identical ($built)."
    else
        echo "CLI: DIFFERS. Published $theirs, built $built."
        cli_ok=false
    fi
fi

$apk_ok && $cli_ok
