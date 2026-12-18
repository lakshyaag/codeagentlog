//! ATIF (Agent Trajectory Interchange Format) export, per Harbor RFC 0001.
//!
//! Emits `ATIF-v1.8`, which Harbor validates and raven-1 reads directly. ATIF has no
//! representation for non-conversational events, model switches, or pi's branches, so
//! those are dropped from `steps` and summarized under `extra.codeagentlog`.

use std::collections::VecDeque;

use serde_json::{Map, Value, json};

use crate::model::{Agent, Block, Role, Session, Turn};
use crate::text::tilde;

pub const SCHEMA_VERSION: &str = "ATIF-v1.8";

/// A child session embedded as an ATIF subagent trajectory.
pub struct Child {
    /// Unique per-document id (`agent:prefix`), also the `SubagentTrajectoryRef.trajectory_id`.
    pub trajectory_id: String,
    /// Native session id (informational on the ref, run-scoped).
    pub session_id: String,
    /// Tool-call id in the parent step that spawned this child, when known.
    pub spawn_ref: Option<String>,
    /// The child's own ATIF trajectory, built recursively.
    pub trajectory: Value,
}

struct Pending {
    id: String,
    name: String,
}

struct Step {
    source: &'static str,
    timestamp: Option<String>,
    model: Option<String>,
    message: String,
    reasoning: Option<String>,
    tool_calls: Vec<Value>,
    results: Vec<Value>,
    extra: Map<String, Value>,
    llm_call_count: Option<u64>,
}

impl Step {
    fn new(source: &'static str, timestamp: Option<String>) -> Step {
        Step {
            source,
            timestamp,
            model: None,
            message: String::new(),
            reasoning: None,
            tool_calls: Vec::new(),
            results: Vec::new(),
            extra: Map::new(),
            llm_call_count: None,
        }
    }

    fn to_value(&self, step_id: usize) -> Value {
        let mut m = Map::new();
        m.insert("step_id".into(), json!(step_id));
        if let Some(ts) = &self.timestamp {
            m.insert("timestamp".into(), json!(ts));
        }
        m.insert("source".into(), json!(self.source));
        m.insert("message".into(), json!(self.message));
        if self.source == "agent" {
            if let Some(model) = &self.model {
                m.insert("model_name".into(), json!(model));
            }
            if let Some(reasoning) = self.reasoning.as_ref().filter(|r| !r.is_empty()) {
                m.insert("reasoning_content".into(), json!(reasoning));
            }
            if !self.tool_calls.is_empty() {
                m.insert("tool_calls".into(), Value::Array(self.tool_calls.clone()));
            }
            if let Some(n) = self.llm_call_count {
                m.insert("llm_call_count".into(), json!(n));
            }
        }
        if !self.results.is_empty() {
            m.insert("observation".into(), json!({ "results": self.results }));
        }
        if !self.extra.is_empty() {
            m.insert("extra".into(), Value::Object(self.extra.clone()));
        }
        Value::Object(m)
    }
}

/// Convert a session's turns to an ATIF trajectory.
///
/// `turns` must already be filtered to the branch and to conversational records.
/// `dropped` is how many source records were left out (events, aux streams, off-branch).
pub fn to_atif(session: &Session, turns: &[Turn], dropped: usize, branch: Option<&str>, children: Vec<Child>) -> Value {
    let mut steps: Vec<Step> = Vec::new();
    let mut pending: VecDeque<Pending> = VecDeque::new();
    // The agent step that owns `pending` and any observations still arriving for it.
    let mut owner: Option<usize> = None;
    // The last agent step while it is still mergeable with a following assistant turn.
    let mut open_agent: Option<usize> = None;
    let mut synth = 0usize;

    for t in turns {
        if t.aux {
            continue;
        }
        let ts = t.ts.map(|ts| ts.to_string());
        match &t.role {
            Role::User => {
                let mut s = Step::new("user", ts);
                s.message = message_text(&t.blocks);
                steps.push(s);
                pending.clear();
                owner = None;
                open_agent = None;
            }
            Role::System | Role::Developer => {
                let mut s = Step::new("system", ts);
                s.message = message_text(&t.blocks);
                steps.push(s);
                pending.clear();
                owner = None;
                open_agent = None;
            }
            Role::Assistant => {
                let idx = match open_agent {
                    // Consecutive assistant records (e.g. thinking then tool call) are one LLM turn.
                    Some(i) if pending.is_empty() => i,
                    _ => {
                        let mut s = Step::new("agent", ts.clone());
                        s.model = session.meta.model.clone();
                        steps.push(s);
                        pending.clear();
                        let i = steps.len() - 1;
                        open_agent = Some(i);
                        owner = Some(i);
                        i
                    }
                };
                for b in &t.blocks {
                    match b {
                        Block::Text { text } => append_line(&mut steps[idx].message, text.trim_end()),
                        Block::Thinking { text } => {
                            if !text.is_empty() {
                                let r = steps[idx].reasoning.get_or_insert_with(String::new);
                                if !r.is_empty() {
                                    r.push('\n');
                                }
                                r.push_str(text.trim_end());
                            }
                        }
                        Block::ToolCall { id, name, args } => {
                            synth += 1;
                            let call_id = id.clone().unwrap_or_else(|| format!("call_{}_{synth}", t.idx));
                            steps[idx].tool_calls.push(json!({
                                "tool_call_id": call_id,
                                "function_name": name,
                                "arguments": arguments(args),
                            }));
                            pending.push_back(Pending { id: call_id, name: name.clone() });
                        }
                        Block::Image { mime, bytes } => {
                            let p = image_placeholder(mime.as_deref(), *bytes);
                            append_line(&mut steps[idx].message, &p);
                        }
                        Block::ToolResult { .. } | Block::Event { .. } => {}
                    }
                }
            }
            Role::Tool => {
                let idx = match owner {
                    Some(i) if steps[i].source == "agent" => i,
                    _ => {
                        let mut s = Step::new("agent", ts.clone());
                        s.llm_call_count = Some(0);
                        s.extra.insert("codeagentlog".into(), json!({ "kind": "orphan_tool_result" }));
                        steps.push(s);
                        let i = steps.len() - 1;
                        owner = Some(i);
                        i
                    }
                };
                let mut last_result: Option<usize> = None;
                for b in &t.blocks {
                    match b {
                        Block::ToolResult { id, name, ok, text } => {
                            let ri = push_result(
                                &mut steps[idx].results,
                                &mut pending,
                                id.as_deref(),
                                name.as_deref(),
                                *ok,
                                text,
                            );
                            last_result = Some(ri);
                        }
                        Block::Image { mime, bytes } => {
                            let p = image_placeholder(mime.as_deref(), *bytes);
                            match last_result {
                                Some(ri) => append_content(&mut steps[idx].results[ri], &p),
                                None => {
                                    steps[idx].results.push(json!({ "content": p }));
                                    last_result = Some(steps[idx].results.len() - 1);
                                }
                            }
                        }
                        Block::Text { text } => append_line(&mut steps[idx].message, text.trim_end()),
                        _ => {}
                    }
                }
                open_agent = None;
            }
            Role::Bash => {
                // pi's bashExecution: a call and its result in one record, no LLM inference.
                let mut s = Step::new("agent", ts);
                s.llm_call_count = Some(0);
                s.extra.insert("codeagentlog".into(), json!({ "kind": "bash_execution" }));
                let mut local: VecDeque<Pending> = VecDeque::new();
                let mut last_result: Option<usize> = None;
                for b in &t.blocks {
                    match b {
                        Block::ToolCall { id, name, args } => {
                            synth += 1;
                            let call_id = id.clone().unwrap_or_else(|| format!("call_{}_{synth}", t.idx));
                            s.tool_calls.push(json!({
                                "tool_call_id": call_id,
                                "function_name": name,
                                "arguments": arguments(args),
                            }));
                            local.push_back(Pending { id: call_id, name: name.clone() });
                        }
                        Block::ToolResult { id, name, ok, text } => {
                            let ri = push_result(&mut s.results, &mut local, id.as_deref(), name.as_deref(), *ok, text);
                            last_result = Some(ri);
                        }
                        Block::Image { mime, bytes } => {
                            let p = image_placeholder(mime.as_deref(), *bytes);
                            match last_result {
                                Some(ri) => append_content(&mut s.results[ri], &p),
                                None => {
                                    s.results.push(json!({ "content": p }));
                                    last_result = Some(s.results.len() - 1);
                                }
                            }
                        }
                        Block::Text { text } => append_line(&mut s.message, text.trim_end()),
                        _ => {}
                    }
                }
                steps.push(s);
                pending.clear();
                owner = None;
                open_agent = None;
            }
            Role::Event | Role::Custom(_) => {}
        }
    }

    if steps.is_empty() {
        let mut s = Step::new("system", None);
        s.extra.insert("codeagentlog".into(), json!({ "kind": "empty_session" }));
        steps.push(s);
    }

    for child in &children {
        let reference = json!([{
            "trajectory_id": child.trajectory_id,
            "session_id": child.session_id,
        }]);
        let mut attached = false;
        if let Some(call_id) = child.spawn_ref.as_deref() {
            if let Some(step) = steps
                .iter_mut()
                .find(|s| s.tool_calls.iter().any(|tc| tc.get("tool_call_id").and_then(Value::as_str) == Some(call_id)))
            {
                if let Some(res) =
                    step.results.iter_mut().find(|r| r.get("source_call_id").and_then(Value::as_str) == Some(call_id))
                {
                    if let Some(obj) = res.as_object_mut() {
                        obj.insert("subagent_trajectory_ref".into(), reference.clone());
                    }
                } else {
                    step.results.push(json!({
                        "source_call_id": call_id,
                        "subagent_trajectory_ref": reference.clone(),
                    }));
                }
                attached = true;
            }
        }
        if !attached && let Some(step) = steps.iter_mut().rev().find(|s| s.source == "agent") {
            step.results.push(json!({ "subagent_trajectory_ref": reference }));
        }
    }

    let m = &session.meta;
    let mut cl = Map::new();
    cl.insert("version".into(), json!(env!("CARGO_PKG_VERSION")));
    cl.insert("agent".into(), json!(m.agent.name()));
    cl.insert("session_id".into(), json!(m.display_id()));
    cl.insert("path".into(), json!(tilde(&m.path)));
    cl.insert("cwds".into(), json!(m.cwds));
    if let Some(t) = &m.title {
        cl.insert("title".into(), json!({ "text": t.text, "source": t.source }));
    }
    if let Some(b) = &m.git_branch {
        cl.insert("git_branch".into(), json!(b));
    }
    if let Some(p) = &m.parent_id {
        cl.insert("parent_id".into(), json!(p));
    }
    if let Some(k) = &m.child_kind {
        cl.insert("child_kind".into(), json!(k));
    }
    cl.insert("started".into(), json!(m.started.to_string()));
    cl.insert("updated".into(), json!(m.updated.to_string()));
    cl.insert("prompt_count".into(), json!(m.prompt_count));
    cl.insert("record_count".into(), json!(m.record_count));
    cl.insert("dropped_records".into(), json!(dropped));
    if let Some(b) = branch {
        cl.insert("branch".into(), json!(b));
    }

    let mut agent = Map::new();
    agent.insert("name".into(), json!(harness_name(m.agent)));
    agent.insert("version".into(), json!("unknown"));
    if let Some(model) = &m.model {
        agent.insert("model_name".into(), json!(model));
    }
    agent.insert("extra".into(), json!({ "codeagentlog": { "version": env!("CARGO_PKG_VERSION") } }));

    let step_values: Vec<Value> = steps.iter().enumerate().map(|(i, s)| s.to_value(i + 1)).collect();
    let total_steps = step_values.len();
    let subagent_values: Vec<Value> = children.into_iter().map(|c| c.trajectory).collect();

    let mut root = Map::new();
    root.insert("schema_version".into(), json!(SCHEMA_VERSION));
    root.insert("session_id".into(), json!(m.id));
    root.insert("trajectory_id".into(), json!(m.display_id()));
    root.insert("agent".into(), Value::Object(agent));
    root.insert(
        "notes".into(),
        json!(format!(
            "Exported by codeagentlog from a {} session. Events, model switches and unselected \
             branches are omitted from steps and summarized in extra.codeagentlog.",
            m.agent.name()
        )),
    );
    root.insert("steps".into(), Value::Array(step_values));
    root.insert("final_metrics".into(), json!({ "total_steps": total_steps }));
    root.insert("extra".into(), json!({ "codeagentlog": Value::Object(cl) }));
    if !subagent_values.is_empty() {
        root.insert("subagent_trajectories".into(), Value::Array(subagent_values));
    }
    Value::Object(root)
}

fn harness_name(a: Agent) -> &'static str {
    match a {
        Agent::Pi => "pi",
        Agent::Claude => "claude-code",
        Agent::Codex => "codex",
        Agent::Cursor => "cursor",
    }
}

fn message_text(blocks: &[Block]) -> String {
    let mut out = String::new();
    for b in blocks {
        match b {
            Block::Text { text } => append_line(&mut out, text.trim_end()),
            Block::Thinking { text } => append_line(&mut out, text.trim_end()),
            Block::ToolResult { text, .. } => append_line(&mut out, text.trim_end()),
            Block::ToolCall { name, .. } => append_line(&mut out, &format!("[tool call: {name}]")),
            Block::Image { mime, bytes } => append_line(&mut out, &image_placeholder(mime.as_deref(), *bytes)),
            Block::Event { summary, .. } => append_line(&mut out, summary),
        }
    }
    out
}

fn append_line(out: &mut String, s: &str) {
    if s.is_empty() {
        return;
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out.push_str(s);
}

fn append_content(result: &mut Value, extra: &str) {
    if let Some(obj) = result.as_object_mut() {
        match obj.get_mut("content") {
            Some(Value::String(s)) => {
                if !s.is_empty() {
                    s.push('\n');
                }
                s.push_str(extra);
            }
            _ => {
                obj.insert("content".into(), json!(extra));
            }
        }
    }
}

fn image_placeholder(mime: Option<&str>, bytes: usize) -> String {
    let mime = mime.unwrap_or("unknown");
    let size = if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{} KB", bytes.div_ceil(1024))
    } else {
        format!("{bytes} B")
    };
    format!("[image: {mime}, {size}]")
}

/// ATIF requires `arguments` to be a JSON object.
fn arguments(args: &Value) -> Value {
    match args {
        Value::Object(_) => args.clone(),
        Value::Null => json!({}),
        Value::String(s) => match serde_json::from_str::<Value>(s) {
            Ok(Value::Object(o)) => Value::Object(o),
            _ => json!({ "value": s }),
        },
        other => json!({ "value": other }),
    }
}

fn take_pending(pending: &mut VecDeque<Pending>, id: Option<&str>, name: Option<&str>) -> Option<String> {
    if let Some(id) = id {
        return pending.iter().position(|p| p.id == id).and_then(|pos| pending.remove(pos)).map(|p| p.id);
    }
    if let Some(name) = name
        && let Some(pos) = pending.iter().position(|p| p.name == name)
    {
        return pending.remove(pos).map(|p| p.id);
    }
    pending.pop_front().map(|p| p.id)
}

fn push_result(
    results: &mut Vec<Value>,
    pending: &mut VecDeque<Pending>,
    id: Option<&str>,
    name: Option<&str>,
    ok: Option<bool>,
    text: &str,
) -> usize {
    let source_call_id = take_pending(pending, id, name);
    let mut r = Map::new();
    if let Some(cid) = source_call_id {
        r.insert("source_call_id".into(), json!(cid));
    }
    r.insert("content".into(), json!(text.trim_end()));
    if ok == Some(false) {
        r.insert("extra".into(), json!({ "is_error": true }));
    }
    results.push(Value::Object(r));
    results.len() - 1
}
