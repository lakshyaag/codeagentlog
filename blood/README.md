# codeagentlog — Blood implementation

The Rust application at the repository root is unchanged. This directory builds an independent CLI with the same nine commands: `ls`, `tree`, `show`, `grep`, `path`, `export`, `doctor`, `setup`, and `guide`.

## Try the preview

Blood previews are separate [GitHub prereleases](https://github.com/lakshyaag/codeagentlog/releases) for Apple Silicon macOS. The regular installers still ship Rust. See the [changelog](CHANGELOG) and [maintainer release steps](RELEASING.md).

After a preview has been published, download and verify it in an empty directory:

```sh
tag=blood-v0.4.0-alpha.1
gh release download "$tag" -R lakshyaag/codeagentlog -p '*.tar.gz*'
shasum -a 256 -c *.tar.gz.sha256
tar -xzf codeagentlog-blood-aarch64-apple-darwin.tar.gz
./codeagentlog-blood --version
mkdir -p "$HOME/.local/bin"
install -m 755 codeagentlog-blood "$HOME/.local/bin/codeagentlog-blood"
```

The archive is not notarized. You can also build from source below. When following suggested commands from the preview, use `codeagentlog-blood` instead of `codeagentlog` to keep using that build. To roll back, remove the preview binary; Rust and its installer are unaffected.

## Build and run

From the repository root, with Blood 0.0.26, Clang and SQLite headers/libraries installed:

```sh
(cd blood && blood pkg fetch && blood build)
./blood/codeagentlog --help
./blood/codeagentlog ls --recent 2
```

The executable doesn't call Rust, Cargo, Node or the SQLite CLI. `host.c` binds system SQLite (`libsqlite3` on macOS/Linux, `winsqlite3` on Windows), local dates, path resolution and terminal operations. Tested on Apple Silicon macOS and Windows x86-64 (experimental in Blood `0.x`). The root Cargo release workflow still packages Rust.

The metadata cache uses a separate `blood_v1` table in `codeagentlog/meta.sqlite`. Use `--no-cache` to skip it. `setup` previews changes unless confirmed interactively or invoked with `--yes`. The standalone binary embeds the shared agent instructions in `skill.blood` followed by tips specific to this implementation.

## Finding a conversation

```sh
./blood/codeagentlog ls --limit 20 --last-prompts 2
./blood/codeagentlog grep 'timeout|retry' --regex --all
./blood/codeagentlog grep timeout --session pi:0199aaaa
./blood/codeagentlog show pi:0199aaaa --chat --head 5
./blood/codeagentlog show pi:0199aaaa --turns 3,8-12,20..23
./blood/codeagentlog grep timeout -s cursor:0199dddd --db
```

`--limit` counts sessions. `--last-prompts` (also `--recent`) counts prompts per session. `grep` searches literally under the current directory by default. Use `--all` across projects, or `--session`/`-s` to search one ID regardless of folder. `show --head` counts records after filtering. Turn ranges are inclusive; overlapping selections return each record once, in transcript order.

`grep --db` searches the Cursor database for discovered Cursor transcripts in scope, including tool results. Unavailable sessions are counted in `skipped_sessions` in JSON. Use `--db` again with `show` or `export`: database and transcript record numbers differ. Reads use a read-only immutable SQLite URI. When older conversation lists are empty, direct `headerLog` entries determine the order if present. Otherwise the CLI reads only the composer's bubble keys, sorting by creation time and then key; this fallback cannot recover branch order not recorded in timestamps.

## Search performance

The cache includes a 1 KiB sampled bitset (base64 encoded) for eligible files of at least 16 KiB. It can reject impossible word matches of seven or more bytes without opening the log. It cannot produce a hit: candidates still go through the parser and matcher. Short words and saturated bitsets use a byte scan; regexes, generated labels and potentially escaped matches take the full parsing path. Most files are read and searched in parallel. For logs over 8 MiB the CLI probes eligible literals in overlapping chunks and parses candidates one at a time to limit peak memory.

## Verification

From the repository root, with Blood 0.0.26, Clang and SQLite headers/libraries installed (add Rust/Cargo, sqlite3 and Node 22+ for differential parity and benchmarks):

```sh
./blood/test.sh
CHECK_PERF=1 node blood/bench.mjs
```

`test.sh` checks and lints Blood, builds the CLI and runs all Blood unit tests (`tests.blood`) and end-to-end CLI contract tests (`cli_tests.blood`, tagged `cli`) against the shared fixtures and golden files in `tests/`. When `Cargo.toml` is present and no filter is passed, it also runs `parity.mjs` to compare structured JSON outputs against Rust and exercise read-only database access, parallel scans, malformed lines, branch cycles, cache invalidation, invalid inputs and export protection.

`bench.mjs [decimal-MB] [sessions] [runs]` generates temporary pi logs with repeated text. Default: 1,600 MB, 400 sessions, five runs per case. It measures median wall time including process startup, validates results, alternates execution order and clears each binary's separate metadata cache before every empty-cache sample. It does **not** evict filesystem pages. Long rare words benefit particularly from the repetitive data; short misses and common hits exercise scans and parsing instead. Try `node blood/bench.mjs 64 2000 7` for many small files.

With `CHECK_PERF=1`, warm `ls` and `tree` must each stay below 100 ms and each measured search below 2 s. `BEAT_RUST=1` additionally requires a strictly faster Blood median on every case, which can be noisy for short commands. These are synthetic workloads, not a guarantee for real logs or regular expressions.
