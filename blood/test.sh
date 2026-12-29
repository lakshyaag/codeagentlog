#!/bin/bash
# Run the Rust CLI tests against Blood, with an isolated, versioned ATIF golden.
set -euo pipefail
cd "$(dirname "$0")/.."
(cd blood && blood check && blood lint && blood test && blood build)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
work=$(cd "$work" && pwd -P)
cp -R Cargo.toml Cargo.lock src skills tests "$work/"
node blood/release.mjs golden > "$work/tests/golden/export_claude.txt"
# Let Cargo resolve the complete dependency graph. Swap only the executable
# in this disposable build, never the user's Rust binary or shared cache.
cargo test --locked --manifest-path "$work/Cargo.toml" --target-dir "$work/target" \
  --test cli --no-run --message-format=json-render-diagnostics > "$work/build.jsonl"
binary=$(jq -ser '.[] | select(.target.name=="codeagentlog" and .executable!=null) | .executable' "$work/build.jsonl")
suite=$(jq -ser '.[] | select(.target.name=="cli" and .executable!=null) | .executable' "$work/build.jsonl")
[[ $binary == "$work/target/"* && $suite == "$work/target/"* ]]
ln -sf "$PWD/blood/codeagentlog" "$binary"
unset UPDATE_GOLDEN
"$suite" "$@"
if [[ $# == 0 ]]; then
  cargo build --release --locked
  node blood/parity.mjs
fi
