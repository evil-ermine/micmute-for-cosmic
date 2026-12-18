#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
project_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# Keep developer account/workspace paths out of panic locations in release ELF files.
# Cargo's encoded form also supports spaces in the paths.
separator=$'\x1f'
encoded_flags="${CARGO_ENCODED_RUSTFLAGS:-}"
if [[ -z "$encoded_flags" && -n "${RUSTFLAGS:-}" ]]; then
    read -r -a task_flags <<< "$RUSTFLAGS"
    for flag in "${task_flags[@]}"; do
        encoded_flags+="${encoded_flags:+$separator}$flag"
    done
fi
encoded_flags+="${encoded_flags:+$separator}--remap-path-prefix=$HOME=/build"
encoded_flags+="$separator--remap-path-prefix=$project_root=/src/micmute-for-cosmic"
export CARGO_ENCODED_RUSTFLAGS="$encoded_flags"
cargo build --locked --release --manifest-path "$project_root/native-ui/Cargo.toml"
