# codeagentlog — Blood implementation

The Rust application at the repository root is unchanged. This directory builds an independent CLI with the same nine commands: `ls`, `tree`, `show`, `grep`, `path`, `export`, `doctor`, `setup`, and `guide`.

## Build and run

From the repository root, with Blood 0.0.26, Clang and SQLite headers/libraries installed:

```sh
(cd blood && blood pkg fetch && blood build)
./blood/codeagentlog --help
./blood/codeagentlog ls --recent 2
```

The executable doesn't call Rust, Cargo, Node or the SQLite CLI. `host.c` binds system SQLite, local dates, path resolution and terminal operations. Tested on Apple Silicon macOS; uses POSIX APIs, not a Windows build. The root Cargo release workflow still packages Rust.

The metadata cache uses a separate `blood_v1` table in `codeagentlog/meta.sqlite`. Use `--no-cache` to skip it. Cursor's `--db` uses a read-only immutable SQLite URI. `setup` previews changes unless confirmed interactively or invoked with `--yes`. The standalone binary embeds the agent instructions in `skill.blood`; keep them in sync with `../skills/codeagentlog/SKILL.md`.

## Verification

From the repository root, with Rust/Cargo, Bash, jq, sqlite3 and Node 22+:

```sh
./blood/test.sh
CHECK_PERF=1 node blood/bench.mjs
```

`test.sh` checks and lints Blood, runs the native-language tests, builds the CLI and compiles the existing `tests/cli.rs` against it without editing the Rust suite or its golden files. `parity.mjs` compares JSON results to a release Rust build using isolated fixture copies, exercises read-only database access and parallel scans, and checks malformed lines, branch cycles, cache invalidation, invalid inputs and export protection.

`bench.mjs [decimal-MB] [sessions] [runs]` generates temporary pi logs and separately populates each binary's metadata cache. Default: 1,600 MB, 400 sessions, five warm runs. It measures wall time including process startup, checks the outputs, alternates warm run order and reports medians. The initial empty-metadata-cache `ls --json` is a single sample per binary. It does **not** evict filesystem pages. With `CHECK_PERF=1`, warm `ls` and `tree` must each stay below 100 ms and each measured search below 2 s. These are synthetic workloads, not a guarantee for arbitrary logs or regular expressions.
