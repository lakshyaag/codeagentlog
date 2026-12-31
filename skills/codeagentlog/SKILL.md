---
name: codeagentlog
description: Find and read past coding-agent conversations (pi, Claude Code, Codex, Cursor) with the codeagentlog CLI. Use when the user refers to a previous or other session, asks what was tried or decided before, or wants to pick up where a session left off.
---

## Past conversations
When the user refers to a previous or other conversation or session (pi, Claude Code, Codex, or Cursor), use
`codeagentlog` instead of reading session files directly:
- `codeagentlog ls --recent 2`: sessions for this folder, newest first, with their last prompts
  (`--near` adds parent folders, `--all` everything, `--agent claude` one agent, `--since 2d` recent ones).
- `codeagentlog show @last --chat --tail 10`: where the previous session here left off.
- `codeagentlog grep <keyword>`: find the session and record; each hit prints the `show` command to open it.
- `codeagentlog show <id> --turns 57~5`: records 52..62; add `--tools full`, `--thinking`, `--events` for more.
- `codeagentlog tree`: which folders have sessions.
- Cursor transcripts lack tool results and thinking: add `--db` to `show` to read them from Cursor's database.
Ids look like `pi:01a1…`, `claude:d3d1…`, `codex:019f…`, `cursor:6089…`; any unique prefix works. Truncated
output ends with the exact command to continue. `codeagentlog <command> --help` lists every flag.

### Search tips
- `codeagentlog ls --limit 20 --last-prompts 2` means 20 sessions, 2 prompts per session. `--recent` also counts prompts, not sessions.
- For a solution from an unspecified project, start with `codeagentlog grep <keyword> --all`. Searches are literal unless you pass `--regex`.
- `codeagentlog grep <keyword> --session <id>` searches one session. Add `--db` for Cursor tool results; use the same flag with `show` or `export` because database numbering differs.
- `codeagentlog show <id> --chat --head 5` shows the first five chat records. `--turns 3,8-12` selects specific record numbers.
