#!/bin/sh
set -eu

ffi_dir=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
target_dir="$ffi_dir/../../target"
debug="$target_dir/debug"
cc=${CC:-cc}

cargo build --manifest-path "$ffi_dir/Cargo.toml" --target-dir "$target_dir"

# Check the linked library as well as the source/header parity Rust test.
# The record ABI markers must never appear in the snapshot library.
case "$(uname -s)" in
    Darwin)
        nm -gUj "$debug/libeikogram_emf_snapshot_ffi.dylib" | sed 's/^_//' > "$debug/snapshot.symbols"
        ;;
    Linux)
        nm -D --defined-only -j "$debug/libeikogram_emf_snapshot_ffi.so" > "$debug/snapshot.symbols"
        ;;
    *)
        echo "unsupported host for C ABI smoke: $(uname -s)" >&2
        exit 2
        ;;
esac

sed -nE 's/^(u?int32_t|void) (emf_[a-z0-9_]+)\(.*/\2/p' "$ffi_dir/include/emf.h" | sort > "$debug/snapshot.expected"
grep '^emf_' "$debug/snapshot.symbols" | sort > "$debug/snapshot.actual"
diff -u "$debug/snapshot.expected" "$debug/snapshot.actual"

for client in abi wmf_snapshot; do
    output="$debug/eikogram-emf-snapshot-ffi-$client"
    "$cc" -std=c11 -Wall -Wextra -Werror -I "$ffi_dir/include" \
        "$ffi_dir/tests/$client.c" -L "$debug" -leikogram_emf_snapshot_ffi \
        -Wl,-rpath,"$debug" -o "$output"
    "$output"
done
