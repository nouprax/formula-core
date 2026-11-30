#!/usr/bin/env bash
# Builds what the Android library needs into formula/native: the UniFFI
# Kotlin, the Rust library for each Android ABI (with cargo-ndk and the
# NDK), and the host's build of it for the JVM tests (Robolectric).
#
#   ABIS        Android ABIs (default: arm64-v8a armeabi-v7a x86_64); empty for none
#   PROFILE     release (default) or dev
#   UNIFFI_LIB, UNIFFI_BINDGEN
#               an already built host library and uniffi-bindgen (CI's
#               build stage); unset, both are built here
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
abis="${ABIS-arm64-v8a armeabi-v7a x86_64}"
profile="${PROFILE:-release}"
dir=$([ "$profile" = dev ] && echo debug || echo "$profile")
out="$here/formula/native"

cd "$root"
case "$(uname -s)" in
    Darwin) name=libformula_core_uniffi.dylib ;;
    *) name=libformula_core_uniffi.so ;;
esac
if [ -z "${UNIFFI_LIB:-}" ]; then
    cargo build -p formula-core-uniffi --profile "$profile"
    UNIFFI_LIB="target/$dir/$name"
fi
bindgen() {
    if [ -n "${UNIFFI_BINDGEN:-}" ]; then
        "$UNIFFI_BINDGEN" "$@"
    else
        cargo run -q -p formula-core-uniffi --features cli --bin uniffi-bindgen -- "$@"
    fi
}

rm -rf "$out"
mkdir -p "$out/kotlin" "$out/host" "$out/jni"
bindgen generate --library "$UNIFFI_LIB" --language kotlin --no-format --out-dir "$out/kotlin"
cp "$UNIFFI_LIB" "$out/host/"

if [ -n "$abis" ]; then
    args=()
    for abi in $abis; do
        case "$abi" in
            arm64-v8a) rustup target add aarch64-linux-android >/dev/null ;;
            armeabi-v7a) rustup target add armv7-linux-androideabi >/dev/null ;;
            x86_64) rustup target add x86_64-linux-android >/dev/null ;;
            x86) rustup target add i686-linux-android >/dev/null ;;
        esac
        args+=(-t "$abi")
    done
    # API 26 is the library's minSdk.
    cargo ndk "${args[@]}" -P 26 -o "$out/jni" build -p formula-core-uniffi --profile "$profile"
fi
echo "Built $out"
