#!/usr/bin/env bash
# Generates Swift and Kotlin bindings into ./bindings from the host build.
#
# UNIFFI_LIB and UNIFFI_BINDGEN name an already built library and
# uniffi-bindgen (CI's, from its build stage); unset, both are built here.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ -z "${UNIFFI_LIB:-}" ]; then
    cargo build -p formula-core-uniffi
    case "$(uname -s)" in
        Darwin) UNIFFI_LIB=target/debug/libformula_core_uniffi.dylib ;;
        MINGW*|MSYS*|CYGWIN*) UNIFFI_LIB=target/debug/formula_core_uniffi.dll ;;
        *) UNIFFI_LIB=target/debug/libformula_core_uniffi.so ;;
    esac
fi

bindgen() {
    if [ -n "${UNIFFI_BINDGEN:-}" ]; then
        "$UNIFFI_BINDGEN" "$@"
    else
        cargo run -q -p formula-core-uniffi --features cli --bin uniffi-bindgen -- "$@"
    fi
}

for lang in swift kotlin; do
    bindgen generate --library "$UNIFFI_LIB" --language "$lang" --out-dir "bindings/$lang"
done
echo "Bindings written to bindings/"
