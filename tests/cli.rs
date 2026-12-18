//! End-to-end tests over small synthetic fixtures shaped like real pi / Claude Code / Codex / Cursor logs.
//!
//! Golden outputs live in `tests/golden/`; regenerate with `UPDATE_GOLDEN=1 cargo test`.

use std::path::{Path, PathBuf};
use std::process::Command;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// Cursor sessions end at the transcript's mtime, so pin it for stable output.
fn pin_cursor_mtimes() {
    static PINNED: std::sync::Once = std::sync::Once::new();
    PINNED.call_once(|| {
        let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_790_850_600); // 2026-10-01T10:30:00Z
        for entry in walkdir::WalkDir::new(fixtures().join("cursor")).into_iter().flatten() {
            if entry.file_type().is_file() {
                let file = std::fs::File::options().append(true).open(entry.path()).unwrap();
                file.set_modified(at).unwrap();
            }
        }
    });
}

/// The binary pointed at the fixtures, with a clean, deterministic environment.
fn command() -> Command {
    pin_cursor_mtimes();
    let fx = fixtures();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_codeagentlog"));
    for var in [
        "PI_SESSION_ID",
        "PI_SESSION_FILE",
        "PI_CODING_AGENT",
        "PI_CODING_AGENT_DIR",
        "CLAUDE_CODE_SESSION_ID",
        "CLAUDECODE",
        "CLAUDE_CONFIG_DIR",
        "CODEX_THREAD_ID",
        "CODEX_SANDBOX",
        "CODEX_CI",
        "CODEX_HOME",
        "CODEAGENTLOG_CURSOR_DB",
        "CURSOR_CONVERSATION_ID",
        "CURSOR_AGENT",
    ] {
        cmd.env_remove(var);
    }
    cmd.env("TZ", "UTC")
        .env("HOME", &fx)
        .arg("--root")
        .arg(format!("pi={}", fx.join("pi").display()))
        .arg("--root")
        .arg(format!("claude={}", fx.join("claude").display()))
        .arg("--root")
        .arg(format!("codex={}", fx.join("codex").display()))
        .arg("--root")
        .arg(format!("cursor={}", fx.join("cursor").display()));
    cmd
}

fn run_env(args: &[&str], env: &[(&str, &str)]) -> (String, String, bool) {
    let mut cmd = command();
    cmd.arg("--no-cache").args(args);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let out = cmd.output().expect("run binary");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.success(),
    )
}

fn run(args: &[&str]) -> String {
    let (stdout, stderr, ok) = run_env(args, &[]);
    assert!(ok, "codeagentlog {args:?} failed: {stderr}");
    stdout
}

/// Golden files compare text with relative ages ("(3d ago)") normalized, since they depend on now.
fn golden(name: &str, actual: &str) {
    let ages = regex::Regex::new(r"\((?:now|\d+(?:m|h|d|w|mo|y) ago)\)").unwrap();
    let actual = &*ages.replace_all(actual, "(AGE)");
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(format!("{name}.txt"));
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("missing {}; run with UPDATE_GOLDEN=1", path.display()));
    assert_eq!(actual, expected, "golden mismatch for {name}");
}

#[test]
fn ls_groups_by_agent_with_titles_and_children() {
    let out = run(&["ls", "/work/proj", "--prompts", "2"]);
    golden("ls", &out);
    assert!(out.contains("\"Benchmark variant planning\"  (session_info)"));
    assert!(out.contains("\"Dataset sync flow\"  (ai-title)"));
    assert!(out.contains("\"Reward grader design\"  (thread_name)"));
    assert!(out.contains("+1 children (general-purpose×1)"));
    assert!(out.contains("+1 children (guardian×1)"));
}

#[test]
fn ls_scopes() {
    assert!(!run(&["ls", "/work/proj", "--here"]).contains("codex:"));
    assert!(run(&["ls", "/work/proj/sub", "--here"]).contains("codex:0199cccc"));
    assert!(run(&["ls", "/work/proj/sub/deeper", "--near"]).contains("pi:0199aaaa"));
    assert!(run(&["ls", "/elsewhere"]).starts_with("no sessions in /elsewhere"));
}

#[test]
fn ls_limit_footer_and_current_marker() {
    let (out, _, ok) =
        run_env(&["ls", "/work", "--limit", "1"], &[("PI_SESSION_ID", "0199aaaa-0000-7000-8000-000000000001")]);
    assert!(ok);
    assert!(out.contains("-- showing 1 of 4. more: codeagentlog ls /work --limit 21"));
    let (out, _, _) = run_env(&["ls", "/work"], &[("PI_SESSION_ID", "0199aaaa-0000-7000-8000-000000000001")]);
    assert!(out.contains("(current)"));
}

#[test]
fn show_pi_follows_active_branch() {
    let out = run(&["show", "pi:0199aaaa"]);
    golden("show_pi", &out);
    assert!(!out.contains("walruses"), "off-branch record hidden by default");
    assert!(out.contains("## [7] assistant"), "numbering stays stable across hidden records");
    assert!(out.contains("-- 1 other branches: --branch e5 | --all-branches"));
    assert!(out.contains("[thinking, 24 chars]"));

    let all = run(&["show", "pi:0199aaaa", "--all-branches", "--thinking"]);
    assert!(all.contains("## [6] assistant · 10:00:04"));
    assert!(all.contains("## [7] assistant · 10:00:05 · branches from [5]"));
    assert!(all.contains("secret plan about zebras"));

    let branch = run(&["show", "pi:0199aaaa", "--branch", "e5"]);
    assert!(branch.contains("walruses") && !branch.contains("Two files found"));
}

#[test]
fn show_claude_merges_split_messages_and_links_children() {
    let out = run(&["show", "claude:1111"]);
    golden("show_claude", &out);
    assert!(out.contains("## [3] assistant"));
    assert!(out.contains("  → Bash {\"command\":\"ls\"}\n  → Agent"), "blocks of msg_1 merged into one record");
    assert!(out.contains("→ child claude:11111111-2222-4333-8444-555555555555/abc123"));
    assert!(out.contains("## [4] tool · Bash · ok"));
}

#[test]
fn show_codex_hides_event_stream_by_default() {
    let out = run(&["show", "codex:0199cccc-0000-7000-8000-000000000001"]);
    golden("show_codex", &out);
    assert!(!out.contains("penguins"));
    assert!(out.contains("# title \"Reward grader design\" (thread_name)"));
    assert!(out.contains("[reasoning, encrypted]"));
    let events = run(&["show", "codex:0199cccc-0000-7000-8000-000000000001", "--events"]);
    assert!(events.contains("## [10] event"));
    assert!(events.contains("penguins"));
}

#[test]
fn show_paginates_and_cuts_oversized_records() {
    let out = run(&["show", "claude:1111", "--max-chars", "300"]);
    assert!(out.contains("-- truncated at 300 chars"));
    let next = out.lines().find_map(|l| l.split("next: ").nth(1)).expect("footer");
    assert!(next.starts_with("codeagentlog show claude:11111111-2222-4333-8444-555555555555 --turns "));
    assert!(next.ends_with("--max-chars 300"));

    let tiny = run(&["show", "claude:1111", "--turns", "3", "--max-chars", "40"]);
    assert!(tiny.contains("chars omitted; full: codeagentlog show claude:11111111-2222-4333-8444-555555555555 --turns 3 --tools full --max-chars 0"));
}

#[test]
fn show_tools_modes() {
    let none = run(&["show", "pi:0199aaaa", "--tools", "none"]);
    assert!(!none.contains("## [5] tool") && !none.contains("→ bash"));
    let full = run(&["show", "pi:0199aaaa", "--tools", "full"]);
    assert!(full.contains("    a.txt\n    b.txt"));
}

#[test]
fn show_accepts_raw_paths() {
    let path = fixtures()
        .join("codex/sessions/2026/10/03/rollout-2026-10-03T08-00-05-0199cccc-0000-7000-8000-000000000002.jsonl");
    let out = run(&["show", path.to_str().unwrap()]);
    assert!(out.contains("# guardian of codex:0199cccc-0000-7000-8000-000000000001"));
}

#[test]
fn grep_reports_hidden_hits_with_reveal_commands() {
    let out = run(&["grep", "zebras", "/work"]);
    assert!(out.contains("[4] assistant thinking:"));
    assert!(out.contains("→ codeagentlog show pi:0199aaaa-0000-7000-8000-000000000001 --turns 4 --thinking"));

    let out = run(&["grep", "walrus", "/work"]);
    golden("grep_walrus", &out);
    assert!(out.contains("--turns 6 --branch e5"));
    assert!(out.contains("child of claude:11111111-2222-4333-8444-555555555555"));

    assert!(run(&["grep", "penguins", "/work"]).starts_with("no matches"));
    assert!(run(&["grep", "penguins", "/work", "--events"]).contains("--turns 10 --events"));
}

#[test]
fn grep_options() {
    assert!(run(&["grep", "ZEBRAS", "/work"]).starts_with("no matches"));
    assert!(run(&["grep", "ZEBRAS", "/work", "-i"]).contains("zebras"));
    assert!(run(&["grep", r"grad(er|e)\b", "/work", "--regex"]).contains("codex:"));
    let roles = run(&["grep", "sync", "/work", "--role", "assistant"]);
    assert!(roles.contains("[7] assistant") && !roles.contains("[2] user"));
}

#[test]
fn ids_resolve_by_prefix_and_report_ambiguity() {
    let out = run(&["path", "0199aaaa"]);
    assert!(out.trim_end().ends_with("0199aaaa-0000-7000-8000-000000000001.jsonl"));
    let (_, err, ok) = run_env(&["path", "codex:0199cccc"], &[]);
    assert!(!ok && err.contains("ambiguous (2 matches)"));
    let (_, err, ok) = run_env(&["path", "nope"], &[]);
    assert!(!ok && err.contains("no session matches"));
}

#[test]
fn tree_counts_roots_and_children() {
    let out = run(&["tree", "/work"]);
    // The `last` column is relative to now; keep the golden file stable.
    let stable: String = out
        .lines()
        .map(|l| match l.trim_end().rsplit_once(' ') {
            Some((head, _)) if !l.starts_with("--") => format!("{}\n", head.trim_end()),
            _ => format!("{l}\n"),
        })
        .collect();
    golden("tree", &stable);
    assert!(out.contains("1+1"));
}

#[test]
fn doctor_counts_unknown_records() {
    let out = run(&["doctor"]);
    assert!(out.contains("unknown record types: mystery_record×1"));
    assert!(out.contains("files 2  sessions 1  children 1"));
}

#[test]
fn json_output_parses() {
    for args in [
        vec!["ls", "/work", "--json"],
        vec!["show", "pi:0199aaaa", "--json"],
        vec!["grep", "sync", "/work", "--json"],
        vec!["tree", "/work", "--json"],
        vec!["doctor", "--json"],
        vec!["path", "pi:0199aaaa", "--json"],
        vec!["guide", "--json"],
    ] {
        let out = run(&args);
        serde_json::from_str::<serde_json::Value>(&out).unwrap_or_else(|e| panic!("{args:?}: {e}\n{out}"));
    }
}

#[test]
fn cache_round_trip_matches_fresh_parse() {
    let dir = std::env::temp_dir().join(format!("codeagentlog-test-{}", std::process::id()));
    let cached = || {
        let out = command().env("XDG_CACHE_HOME", &dir).args(["ls", "/work"]).output().unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    let first = cached();
    let second = cached();
    assert!(dir.join("codeagentlog/meta.sqlite").exists());
    assert_eq!(first, second);
    assert_eq!(first, run(&["ls", "/work"]));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn show_chat_role_and_around() {
    let chat = run(&["show", "claude:1111", "--chat"]);
    assert!(chat.contains("## [2] user") && chat.contains("## [7] assistant"));
    assert!(!chat.contains("## [3]") && !chat.contains("## [4] tool") && !chat.contains("· attachment"));

    let roles = run(&["show", "pi:0199aaaa", "--role", "user,bash"]);
    assert!(roles.contains("## [3] user") && roles.contains("## [10] bash") && !roles.contains("## [4] assistant"));

    // --tail counts records in the current view, not raw records.
    let tail = run(&["show", "claude:1111", "--chat", "--tail", "1"]);
    assert!(tail.contains("## [7] assistant") && !tail.contains("## [2] user"));

    let around = run(&["show", "pi:0199aaaa", "--turns", "4~1"]);
    assert!(around.contains("## [3]") && around.contains("## [5]") && !around.contains("## [7]"));
}

#[test]
fn last_shortcut_skips_current_session() {
    // Build two pi sessions whose cwd is a real temp folder, then run from that folder.
    let tmp = std::env::temp_dir().join(format!("codeagentlog-last-{}", std::process::id()));
    let project = tmp.join("project");
    let sessions = tmp.join("pi/sessions/proj");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(&sessions).unwrap();
    let project = project.canonicalize().unwrap();
    for (id, minute) in [("older", 1), ("newer", 2)] {
        let header = serde_json::json!({"type": "session", "id": id, "cwd": project, "timestamp": format!("2026-10-01T10:0{minute}:00Z")});
        std::fs::write(sessions.join(format!("{id}.jsonl")), format!("{header}\n")).unwrap();
    }
    let path = |env: &[(&str, &str)]| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_codeagentlog"));
        cmd.current_dir(&project)
            .env_remove("PI_SESSION_ID")
            .env_remove("PI_SESSION_FILE")
            .env_remove("PI_CODING_AGENT");
        let root = |agent: &str| format!("{agent}={}", tmp.join(agent).display());
        cmd.arg("--no-cache");
        for agent in ["pi", "claude", "codex", "cursor"] {
            cmd.args(["--root", &root(agent)]);
        }
        cmd.args(["path", "@last:pi"]);
        cmd.envs(env.iter().copied());
        String::from_utf8(cmd.output().unwrap().stdout).unwrap()
    };
    assert!(path(&[]).contains("newer.jsonl"));
    assert!(path(&[("PI_SESSION_ID", "newer")]).contains("older.jsonl"), "the current session is skipped");
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn ls_recent_prompts() {
    let out = run(&["ls", "/work/proj", "--recent", "1", "--agent", "codex"]);
    assert!(out.contains("last: design the reward grader"));
    assert!(!out.contains("AGENTS.md"));
}

#[test]
fn grep_suggests_show_command_and_marks_current() {
    let (out, _, _) =
        run_env(&["grep", "sync", "/work"], &[("CLAUDE_CODE_SESSION_ID", "11111111-2222-4333-8444-555555555555")]);
    assert!(out.contains("(current)"));
    assert!(out.contains("→ codeagentlog show claude:11111111-2222-4333-8444-555555555555 --turns 2~5"));
}

#[test]
fn grep_ignores_bookkeeping_ids() {
    assert!(run(&["grep", "11111111-2222", "/work"]).starts_with("no matches"));
}

#[test]
fn color_only_when_asked_or_on_a_terminal() {
    assert!(!run(&["ls", "/work"]).contains('\x1b'), "piped output stays plain");
    assert!(run(&["ls", "/work", "--color", "always"]).contains("\x1b["));
    assert!(!run(&["ls", "/work", "--color", "always", "--json"]).contains('\x1b'));
}

const CURSOR_ID: &str = "cursor:0199dddd-0000-7000-8000-000000000001";

#[test]
fn show_cursor_unwraps_prompts_and_links_subagents() {
    let out = run(&["show", "cursor:0199dddd"]);
    golden("show_cursor", &out);
    assert!(out.contains("# cursor:0199dddd-0000-7000-8000-000000000001 · /work/proj"), "cwd from tool paths");
    assert!(out.contains("## [1] user · 10:00:00\nwhy does the otter parser drop the last line?\n"));
    assert!(out.contains("<attached_files>src/otter.rs</attached_files>\nadd a test for it"));
    assert!(out.contains("· turn_ended: error: User aborted request"));
    assert!(out.contains("# 2026-10-01 10:00 → 10:30"), "ends at the transcript's mtime");
    assert!(out.contains(&format!("# timestamps, thinking, tool results: codeagentlog show {CURSOR_ID} --db")));
    assert!(out.contains(&format!("#   {CURSOR_ID}/0199dddd-0000-7000-8000-000000000002 (subagent")));

    let ls = run(&["ls", "/work/proj", "--agent", "cursor"]);
    assert!(ls.contains("+1 children (subagent×1)"));
    let (ls, _, _) = run_env(
        &["ls", "/work/proj", "--agent", "cursor"],
        &[("CURSOR_CONVERSATION_ID", "0199dddd-0000-7000-8000-000000000001")],
    );
    assert!(ls.contains("(current)"));
}

/// A minimal `state.vscdb` holding the fixture session's conversation.
fn cursor_db(dir: &Path) -> PathBuf {
    let path = dir.join("state.vscdb");
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch("CREATE TABLE cursorDiskKV (key TEXT UNIQUE ON CONFLICT REPLACE, value BLOB)").unwrap();
    let id = "0199dddd-0000-7000-8000-000000000001";
    let headers: Vec<_> = ["u1", "a1", "a2", "a3"].iter().map(|b| serde_json::json!({"bubbleId": b})).collect();
    let composer = serde_json::json!({"name": "Otter parser fix", "fullConversationHeadersOnly": headers});
    let bubbles = [
        (
            "u1",
            serde_json::json!({"type": 1, "text": "why does the otter parser drop the last line?", "createdAt": "2026-10-01T10:00:01Z"}),
        ),
        (
            "a1",
            serde_json::json!({"type": 2, "text": "", "thinking": {"text": "check the loop bound"}, "createdAt": "2026-10-01T10:00:02Z"}),
        ),
        (
            "a2",
            serde_json::json!({"type": 2, "text": "", "createdAt": "2026-10-01T10:00:03Z", "toolFormerData": {
            "name": "read_file_v2", "status": "completed", "toolCallId": "tool_1",
            "params": "{\"targetFile\":\"/work/proj/src/otter.rs\"}",
            "result": "{\"contents\":\"for i in 0..n - 1 {\"}"}}),
        ),
        ("a3", serde_json::json!({"type": 2, "text": "", "createdAt": "2026-10-01T10:00:04Z"})),
    ];
    let put = |key: String, value: serde_json::Value| {
        conn.execute("INSERT INTO cursorDiskKV VALUES (?1, ?2)", rusqlite::params![key, value.to_string()]).unwrap();
    };
    put(format!("composerData:{id}"), composer);
    for (bubble, value) in bubbles {
        put(format!("bubbleId:{id}:{bubble}"), value);
    }
    path
}

#[test]
fn show_cursor_db_reads_the_full_conversation() {
    let dir = std::env::temp_dir().join(format!("codeagentlog-cursor-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = cursor_db(&dir);
    let env = [("CODEAGENTLOG_CURSOR_DB", db.to_str().unwrap())];
    let show = |args: &[&str]| {
        let (out, err, ok) = run_env(&[&["show", "cursor:0199dddd", "--db"], args].concat(), &env);
        assert!(ok, "{err}");
        out
    };

    let out = show(&["--thinking", "--tools", "full"]);
    assert!(out.contains("# title \"Otter parser fix\" (cursor-db)"));
    assert!(out.contains("# from Cursor's database"));
    assert!(out.contains("## [1] user · 10:00:01"));
    assert!(out.contains("check the loop bound"));
    assert!(out.contains("→ read_file_v2"));
    assert!(out.contains("## [4] tool · read_file_v2 · ok · 10:00:03\n  ← 1 lines, 19 chars\n    for i in 0..n - 1 {"));
    assert!(!out.contains("## [5]"), "empty placeholder hidden without --events");
    assert!(show(&["--events"]).contains("## [5] assistant"));

    let paged = show(&["--max-chars", "120"]);
    assert!(paged.lines().any(|l| l.contains("next: codeagentlog show") && l.contains(" --db")));

    let (_, err, ok) = run_env(&["show", "claude:1111", "--db"], &env);
    assert!(!ok && err.contains("--db only applies to cursor sessions"));
    let (_, err, ok) =
        run_env(&["show", "cursor:0199dddd", "--db"], &[("CODEAGENTLOG_CURSOR_DB", "/nonexistent.vscdb")]);
    assert!(!ok && err.contains("Cursor's database not found"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn setup_writes_only_with_approval() {
    let home = std::env::temp_dir().join(format!("codeagentlog-setup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    for agent in [".claude", ".codex"] {
        std::fs::create_dir_all(home.join(agent)).unwrap();
    }
    let setup = |args: &[&str]| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_codeagentlog"));
        for var in ["CLAUDE_CONFIG_DIR", "CODEX_HOME", "PI_CODING_AGENT_DIR"] {
            cmd.env_remove(var);
        }
        let out = cmd.env("HOME", &home).arg("setup").args(args).stdin(std::process::Stdio::null()).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8(out.stdout).unwrap()
    };
    let claude = home.join(".claude/skills/codeagentlog/SKILL.md");
    let shared = home.join(".agents/skills/codeagentlog/SKILL.md");

    // Without --yes and without a terminal: list the plan, write nothing.
    let plan = setup(&[]);
    assert!(plan.contains("create   ~/.claude/skills/codeagentlog/SKILL.md  (Claude Code)"), "{plan}");
    assert!(plan.contains("create   ~/.agents/skills/codeagentlog/SKILL.md  (Codex)"), "{plan}");
    assert!(plan.contains("Nothing was written") && plan.contains("codeagentlog setup --yes"));
    assert!(!claude.exists() && !shared.exists());

    setup(&["--yes"]);
    let skill = std::fs::read_to_string(&claude).unwrap();
    assert!(skill.starts_with("---\nname: codeagentlog\n"));
    assert_eq!(std::fs::read_to_string(&shared).unwrap(), skill);
    assert!(skill.ends_with(&run(&["guide"])), "guide is the skill without its frontmatter");
    assert!(setup(&[]).contains("installed and up to date"));

    std::fs::write(&shared, "old").unwrap();
    assert!(setup(&[]).contains("update   ~/.agents/skills/codeagentlog/SKILL.md"));

    assert!(setup(&["--remove"]).contains("Nothing was written"));
    assert!(claude.exists());
    setup(&["--remove", "--yes"]);
    assert!(!claude.exists() && !shared.exists());
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn export_claude_atif_with_subagent() {
    let out = run(&["export", "claude:11111111"]);
    golden("export_claude", &out);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["schema_version"], "ATIF-v1.8");
    assert_eq!(v["agent"]["name"], "claude-code");
    let steps = v["steps"].as_array().unwrap();
    assert_eq!(steps[0]["source"], "user");
    assert_eq!(steps[1]["tool_calls"][0]["tool_call_id"], "toolu_1");
    assert_eq!(steps[1]["observation"]["results"][0]["source_call_id"], "toolu_1");
    assert_eq!(steps[1]["tool_calls"][1]["arguments"]["description"], "Inspect datasets");
    assert_eq!(
        steps[1]["observation"]["results"][1]["subagent_trajectory_ref"][0]["trajectory_id"],
        "claude:11111111-2222-4333-8444-555555555555/abc123"
    );
    let sub = &v["subagent_trajectories"][0];
    assert_eq!(sub["trajectory_id"], "claude:11111111-2222-4333-8444-555555555555/abc123");
    assert_eq!(sub["steps"][1]["message"], "Datasets look fine: walrus-free.");
    for (i, step) in steps.iter().enumerate() {
        assert_eq!(step["step_id"], i + 1, "step ids are sequential from 1");
    }
}

#[test]
fn export_pi_follows_branch_and_marks_deterministic_steps() {
    let out = run(&["export", "pi:0199aaaa"]);
    assert!(!out.contains("walruses"), "off-branch record is not exported by default");
    assert!(out.contains("secret plan about zebras"), "thinking becomes reasoning_content");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let steps = v["steps"].as_array().unwrap();
    assert_eq!(steps[1]["tool_calls"][0]["tool_call_id"], "call_1");
    assert_eq!(steps[1]["observation"]["results"][0]["source_call_id"], "call_1");
    let bash = steps.iter().find(|s| s["extra"]["codeagentlog"]["kind"] == "bash_execution").unwrap();
    assert_eq!(bash["llm_call_count"], 0);
    assert!(bash.get("model_name").is_none() && bash.get("reasoning_content").is_none());
    assert_eq!(bash["observation"]["results"][0]["content"], "clean");
    assert_eq!(v["extra"]["codeagentlog"]["branch"], "e9");

    let all = run(&["export", "pi:0199aaaa", "--all-branches"]);
    assert!(all.contains("walruses"));
    let all: serde_json::Value = serde_json::from_str(&all).unwrap();
    assert!(all["extra"]["codeagentlog"].get("branch").is_none());
}

#[test]
fn export_atif_to_file_and_without_subagents() {
    let dir = std::env::temp_dir().join(format!("codeagentlog-export-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("nested/trajectory.json");
    let out = run(&["export", "claude:11111111", "--no-subagents", "-o", path.to_str().unwrap()]);
    assert!(out.starts_with("wrote "), "{out}");
    let text = std::fs::read_to_string(&path).unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(v.get("subagent_trajectories").is_none());
    assert!(!text.contains("subagent_trajectory_ref"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn export_cursor_embeds_child_sessions() {
    let out = run(&["export", "cursor:0199dddd"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        v["subagent_trajectories"][0]["trajectory_id"],
        "cursor:0199dddd-0000-7000-8000-000000000001/0199dddd-0000-7000-8000-000000000002"
    );
    assert!(out.contains("subagent_trajectory_ref"));
}
