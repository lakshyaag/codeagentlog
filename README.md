# codeagentlog

[![CI](https://github.com/lakshyaag/codeagentlog/actions/workflows/ci.yml/badge.svg)](https://github.com/lakshyaag/codeagentlog/actions/workflows/ci.yml)

Find and read your past coding-agent conversations from the terminal:
[pi](https://github.com/badlogic/pi-mono), [Claude Code](https://www.anthropic.com/claude-code),
[Codex](https://github.com/openai/codex), and [Cursor](https://cursor.com), all in one place,
organized by the folder you worked in.

Every coding agent saves its history to disk, each in its own format, usually as multi-MB JSONL
files. Whenever I wanted "what did we try in this repo last week?" — or worse, whenever an agent
wanted to know — the answer was another throwaway `jq` parser. This is the tool I wanted instead:
read-only, works offline, meant to be read by agents as much as by people.

![codeagentlog listing, searching, and opening sessions from pi, Claude Code, and Cursor](docs/demo.gif)

```console
$ codeagentlog grep "rate limit" --since 7d
claude:d3d1f0a2-5c1e-4b7a-9e0f-2a6c8b1d4e37  ~/code/api  2026-10-14  6 prompts  212 records
  [57] user: why do the retries keep hitting the rate limit?
  [61] assistant: The backoff resets on every request, so the client never actually waits…
  → codeagentlog show claude:d3d1f0a2-5c1e-4b7a-9e0f-2a6c8b1d4e37 --turns 57~5
```

Every hit ends with the exact command to open it.

## Install

macOS (Apple Silicon) and Linux (x86_64):

```sh
curl -fsSL https://github.com/lakshyaag/codeagentlog/releases/latest/download/codeagentlog-installer.sh | sh
```

Windows (x86_64), in PowerShell:

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/lakshyaag/codeagentlog/releases/latest/download/codeagentlog-installer.ps1 | iex"
```

Or grab a binary directly from [Releases](https://github.com/lakshyaag/codeagentlog/releases), or
build from source with [Blood](https://github.com/anomalyco/blood) `0.0.26`, Clang, and system
SQLite (`libsqlite3` on macOS/Linux, `winsqlite3` on Windows):

```sh
blood pkg fetch && blood build
install -m 755 codeagentlog "$HOME/.local/bin/codeagentlog"
```

<details>
<summary>Or have your agent do it</summary>

Paste this into Claude Code, Codex, pi, or Cursor:

```text
Install codeagentlog (https://github.com/lakshyaag/codeagentlog), a CLI for reading past coding-agent sessions.
1. Run: curl -fsSL https://github.com/lakshyaag/codeagentlog/releases/latest/download/codeagentlog-installer.sh | sh
   On Windows instead: powershell -ExecutionPolicy Bypass -c "irm https://github.com/lakshyaag/codeagentlog/releases/latest/download/codeagentlog-installer.ps1 | iex"
   It installs to ~/.local/bin; use that path if the command isn't found yet.
2. Run `codeagentlog setup`. It writes nothing; it lists the skill files it would add. Show me the list and
   wait for my OK before running it with --yes.
3. Run `codeagentlog doctor` and tell me which agents' sessions it found.
```

</details>

## Quick start

```sh
codeagentlog ls                          # sessions in this folder, newest first
codeagentlog show @last --chat --tail 10 # where the last session here left off
codeagentlog grep "flaky test"           # search everything, every agent
codeagentlog tree ~/code                 # which folders have sessions, per agent
```

## Let your agents use it

This is the part I built it for. `codeagentlog setup` installs a skill file for each agent you
have — `~/.claude/skills/` for Claude Code, `~/.agents/skills/` for Codex, pi, and Cursor (Cursor
reads both) — so they reach for the tool on their own. It shows you the files first and only
writes with `--yes`. `--remove` takes them back out, and re-running it after an upgrade refreshes
the skill (`doctor` says when it's stale). For an agent without skills support,
`codeagentlog guide >> AGENTS.md` writes the same instructions into your AGENTS.md.

After that, "pick up where the last session left off" and "how did we fix this in the other repo?"
just work. When an agent runs it, output is plain text — no colors, no pager — and long output is
cut off with the exact command to see the rest. The agent's own session is marked `(current)` so
it doesn't read itself back.

## Usage

### Find sessions

```sh
codeagentlog ls --recent 2               # also show the last 2 prompts of each session
codeagentlog ls --limit 20 --last-prompts 2
codeagentlog ls --near --since 2d        # include parent folders, only the last 2 days
codeagentlog ls --all --agent codex      # every Codex session, anywhere
codeagentlog tree ~/Projects --depth 2
```

### Search

```sh
codeagentlog grep "rate limit" --all                  # literal search across all projects
codeagentlog grep 'timeout|retry' --regex --all       # regular expression search
codeagentlog grep timeout --session pi:0199aaaa       # search one session regardless of folder
codeagentlog grep timeout -s cursor:0199dddd --db     # include Cursor database tool output
```

### Read one

```sh
codeagentlog show claude:d3d1                        # any unique id prefix works
codeagentlog show @last:codex                        # newest Codex session here
codeagentlog show pi:01a1 --chat --head 5            # first 5 chat records
codeagentlog show pi:01a1 --turns 57~5               # records 52 to 62
codeagentlog show pi:01a1 --turns 3,8-12,20..23      # comma-separated + inclusive ranges
codeagentlog show codex:019f --turns 40..80 --tools full --thinking --events
codeagentlog show claude:d3d1 --role user            # only your prompts
codeagentlog show cursor:6089 --db --tools full      # Cursor, with tool output (see below)
codeagentlog path claude:d3d1                        # where the transcript file lives
```

A session can be named `agent:prefix`, any unique prefix, a file path, or `@last` /
`@last:<agent>` — the newest session under the current folder, not counting the one you're in.

### Everything else

- `--json` works on every command.
- `doctor` shows which agent dirs were found, how many sessions each has, and anything that
  failed to parse.
- On a terminal (macOS/Linux), output is colored and paged with `less -FRX`. `--color always|never`,
  `NO_COLOR`, `FORCE_COLOR`, `--no-pager`, and `$CODEAGENTLOG_PAGER` / `$PAGER` change that.

### Export a trajectory

```sh
codeagentlog export claude:d3d1 > trajectory.json          # ATIF-v1.8 on stdout
codeagentlog export pi:01a1 -o out/trajectory.json         # write to a file
codeagentlog export pi:01a1 --branch e5 --no-subagents     # a specific branch, no embedded children
```

`export` writes [ATIF](https://docs.harborframework.com/agents/atif), the Harbor Agent Trajectory
Interchange Format: full text, thinking (`reasoning_content`), tool calls, their results
(`observation.results` with `source_call_id`), and timestamps. Child sessions are embedded as
`subagent_trajectories` and linked from the tool call that spawned them (`--no-subagents` skips
them). Events and model switches have no ATIF equivalent; they are counted in
`extra.codeagentlog.dropped_records`. The output passes Harbor's trajectory validator and is
accepted as-is by trajectory models such as LangChain's raven-1. Export pins ATIF-v1.8: v2.0 is
still a working draft and raven-1 only reads v1.x objects with `steps`. `--db` reads Cursor's database
view, which has tool results and thinking that its transcripts omit.

## How it behaves

- Records are numbered once, in file order. `--events`, `--tools none`, and `--branch` hide
  records but never renumber them, so a `[57]` from `grep` or `ls` always means the same record.
- Nothing is filtered by judgment. Every record is there; narrow it down yourself with `--role`,
  `--turns`, `--agent`, `--since`, `--tools`, and `--events`.
- Hidden doesn't mean unsearchable: thinking, Codex `event_msg` records, and abandoned pi branches
  are hidden by default but still searched by `grep`, and each hit says which flags reveal them.
- Subagent threads (pi, Claude, Codex, Cursor) nest under the session that started them in `ls`
  (`--children` expands them), and `grep` always searches them.
- Repeated searches stay fast via a 1 KiB sampled bitset signature per file in the metadata cache,
  parallel parsing, and bounded chunked reads for logs over 8 MiB.

## Where the data comes from

| Agent | Default location | Override |
|---|---|---|
| pi | `~/.pi/agent/sessions/` | `PI_CODING_AGENT_DIR` |
| Claude Code | `~/.claude/projects/` | `CLAUDE_CONFIG_DIR` |
| Codex | `~/.codex/sessions/`, `~/.codex/archived_sessions/` | `CODEX_HOME` |
| Cursor | `~/.cursor/projects/*/agent-transcripts/` | `--root cursor=PATH` |

`--root agent=PATH` points any agent at a different home dir (e.g. `--root codex=/tmp/codex`).
Agents that aren't installed are skipped.

**Cursor:** transcript files leave out tool output, thinking, and most timestamps. `show <id> --db`,
`grep --db`, and `export --db` read the same conversation from Cursor's own database (`state.vscdb`
in its app-data dir, or `$CODEAGENTLOG_CURSOR_DB`). The database view has extra records, so record
numbers differ from the transcript view.

**Privacy:** everything stays local — no network requests, no writes to agent files (Cursor's
database is opened read-only with an immutable SQLite URI, without locking it). The only writes are
the skill folder you approve in `setup` and a metadata cache at `$XDG_CACHE_HOME/codeagentlog/meta.sqlite`
(`%LOCALAPPDATA%\codeagentlog\meta.sqlite` on Windows), safe to delete anytime (`--no-cache` skips it).

## Development

Built in [Blood](https://github.com/anomalyco/blood) (`0.0.26`) with a small C shim (`host.c`) for
system SQLite, local dates, path canonicalization, and terminal operations. (The archived Rust
implementation remains available at tag `v0.3.0`.)

```sh
blood pkg fetch                 # fetch pinned dependencies
./test.sh                       # check, lint, build, and run unit + CLI contract tests
CHECK_PERF=1 node bench.mjs     # synthetic performance suite
```

Key modules:
- `model.blood`, `options.blood`, `parse.blood` — core types, CLI flags, and JSONL parsing
- `adapters.blood`, `branches.blood`, `cursor.blood` — pi, Claude Code, Codex, and Cursor adapters
- `catalog.blood`, `filter.blood` — discovery, SQLite metadata cache (`blood_v1`), and scope filtering
- `list.blood`, `show.blood`, `search.blood`, `export.blood`, `setup.blood` — CLI commands
- `tests.blood`, `cli_tests.blood` — unit tests and end-to-end CLI contract tests against `tests/fixtures/` and `tests/golden/`

The design is in [docs/SPEC.md](docs/SPEC.md). See [CHANGELOG](CHANGELOG) and
[RELEASING.md](RELEASING.md) for releases.

Adding another agent means writing one adapter. Issues and PRs are welcome.

## License

[MIT](LICENSE)
