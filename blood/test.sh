#!/bin/bash
# Check, lint, build and run Blood unit and CLI contract tests.
# When the Rust crate is present and no test filter is passed, also run JSON parity checks.
set -euo pipefail
cd "$(dirname "$0")/.."
(
  cd blood
  blood check
  blood lint
  blood build
  BLOOD_NO_VERDICT_CACHE=1 blood test "$@"
)
if [[ $# == 0 && -f Cargo.toml ]]; then
  cargo build --release --locked
  node blood/parity.mjs
fi
