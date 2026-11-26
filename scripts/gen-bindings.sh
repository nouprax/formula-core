#!/usr/bin/env bash
# Generates Swift and Kotlin bindings into ./bindings from the host build.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build -p mathcore-uniffi
case "$(uname -s)" in
  Darwin) lib=target/debug/libmathcore_uniffi.dylib ;;
  MINGW*|MSYS*|CYGWIN*) lib=target/debug/mathcore_uniffi.dll ;;
  *) lib=target/debug/libmathcore_uniffi.so ;;
esac

for lang in swift kotlin; do
  cargo run -q -p mathcore-uniffi --features cli --bin uniffi-bindgen -- \
    generate --library "$lib" --language "$lang" --out-dir "bindings/$lang"
done
echo "Bindings written to bindings/"
