#!/bin/bash
# Check, lint, build and run unit and CLI contract tests.
set -euo pipefail
cd "$(dirname "$0")"
blood check
blood lint
blood build
BLOOD_NO_VERDICT_CACHE=1 blood test "$@"
