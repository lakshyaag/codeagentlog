#!/bin/bash
# Run the existing black-box contract unchanged, overriding only Cargo's binary path.
set -euo pipefail
cd "$(dirname "$0")/.."
(cd blood && blood check && blood lint && blood test && blood build)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cargo test --locked --test cli --no-run --message-format=json > "$work/build.jsonl"
deps=()
for name in regex rusqlite serde_json walkdir; do
  file=$(jq -r --arg name "$name" 'select(.reason=="compiler-artifact" and .target.name==$name) | .filenames[] | select(endswith(".rlib"))' "$work/build.jsonl" | tail -1)
  deps+=(--extern "$name=$file")
done
CARGO_MANIFEST_DIR="$PWD" CARGO_BIN_EXE_codeagentlog="$PWD/blood/codeagentlog" \
  rustc --test --edition 2024 tests/cli.rs -L "dependency=$(dirname "$file")" "${deps[@]}" -o "$work/cli"
unset UPDATE_GOLDEN
"$work/cli" "$@"
if [[ $# == 0 ]]; then
  cargo build --release --locked
  node blood/parity.mjs
fi
