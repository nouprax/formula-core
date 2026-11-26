#!/usr/bin/env bash
# Generates Swift and Kotlin bindings into ./bindings from the host build.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build -p math-core-uniffi
case "$(uname -s)" in
  Darwin) lib=target/debug/libmath_core_uniffi.dylib ;;
  MINGW*|MSYS*|CYGWIN*) lib=target/debug/math_core_uniffi.dll ;;
  *) lib=target/debug/libmath_core_uniffi.so ;;
esac

for lang in swift kotlin; do
  cargo run -q -p math-core-uniffi --features cli --bin uniffi-bindgen -- \
    generate --library "$lib" --language "$lang" --out-dir "bindings/$lang"
done
echo "Bindings written to bindings/"
