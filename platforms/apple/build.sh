#!/usr/bin/env bash
# Builds what Package.swift needs, on macOS: the Rust library for each
# Apple platform as FormulaCoreFFI.xcframework, and the UniFFI bindings as
# Sources/FormulaCoreBindings. TARGETS overrides the Rust targets.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
targets="${TARGETS:-aarch64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim}"

cd "$root"
args=()
for t in $targets; do
    rustup target add "$t" >/dev/null
    cargo build -p formula-core-uniffi --release --target "$t"
    args+=(-library "target/$t/release/libformula_core_uniffi.a" -headers "$here/build/headers")
done

# The bindings, from the macOS library's metadata.
cargo build -p formula-core-uniffi --release
cargo run -q -p formula-core-uniffi --features cli --bin uniffi-bindgen -- generate \
    --library target/release/libformula_core_uniffi.dylib --language swift --out-dir "$here/build/swift"

rm -rf "$here/build/headers" "$here/FormulaCoreFFI.xcframework"
mkdir -p "$here/build/headers" "$here/Sources/FormulaCoreBindings"
cp "$here/build/swift/FormulaCoreFFI.h" "$here/build/headers/"
cp "$here/build/swift/FormulaCoreFFI.modulemap" "$here/build/headers/module.modulemap"
cp "$here/build/swift/FormulaCoreBindings.swift" "$here/Sources/FormulaCoreBindings/"
xcodebuild -create-xcframework "${args[@]}" -output "$here/FormulaCoreFFI.xcframework"
echo "Built $here/FormulaCoreFFI.xcframework"
