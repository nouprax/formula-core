#!/usr/bin/env bash
# Builds the web package: the WASM module (wasm-bindgen --target web) into
# pkg/ and the TypeScript wrapper into dist/. Needs wasm-bindgen-cli at the
# version of the workspace's wasm-bindgen. WASM names an already built
# module (CI's, from its build stage); unset, it is built here.
set -euo pipefail
cd "$(dirname "$0")"
root=../..
if [ -z "${WASM:-}" ]; then
    cargo build --manifest-path "$root/Cargo.toml" -p formula-core-wasm --target wasm32-unknown-unknown --release
    WASM="$root/target/wasm32-unknown-unknown/release/formula_core_wasm.wasm"
fi
wasm-bindgen --target web --out-dir pkg "$WASM"
npx tsc -p .
