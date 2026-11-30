#!/bin/sh
set -eu

EXPECTED_VERSION="23.1.3"
REPO_CLANG_FORMAT="$PWD/.tools/clang-format/$EXPECTED_VERSION/venv/bin/clang-format"
if [ -n "${CLANG_FORMAT:-}" ]; then
    :
elif [ -x "$REPO_CLANG_FORMAT" ]; then
    CLANG_FORMAT=$REPO_CLANG_FORMAT
else
    CLANG_FORMAT=clang-format
fi

actual_version=$($CLANG_FORMAT --version | sed -E 's/.*version ([0-9]+\.[0-9]+\.[0-9]+).*/\1/')
if [ "$actual_version" != "$EXPECTED_VERSION" ]; then
    echo "Expected clang-format $EXPECTED_VERSION, found $actual_version" >&2
    exit 1
fi

case "${1:-}" in
    "")
        clang_format_args="-i"
        ;;
    --check)
        clang_format_args="--dry-run --Werror"
        ;;
    *)
        echo "Usage: $0 [--check]" >&2
        exit 2
        ;;
esac

# The FFI header, the C smoke test and the Windows C++ header and sample: every C and C++ file in the repository.
# clang_format_args holds several flags and is split on purpose.
# shellcheck disable=SC2086
git ls-files -z '*.c' '*.h' '*.cpp' '*.hpp' | xargs -0 "$CLANG_FORMAT" $clang_format_args
