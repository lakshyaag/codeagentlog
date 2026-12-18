use std::collections::HashSet;
use std::fs;

use anyhow::{Context, Result};

use super::{Ctx, load_session};
use crate::branches::Branches;
use crate::catalog::Catalog;
use crate::export::atif::{self, Child};
use crate::model::{Role, Session, Turn};
use crate::text::tilde;
use crate::{ExportArgs, ExportFormat};

pub fn run(ctx: &Ctx, args: ExportArgs) -> Result<String> {
    let catalog = ctx.catalog(&[]);
    let (session, entry) = load_session(ctx, &catalog, &args.id, args.db)?;
    let node = build_node(ctx, &catalog, entry, session, &args)?;
    let value = match args.format {
        ExportFormat::Atif => node.into_atif(),
    };
    let mut text = serde_json::to_string_pretty(&value)?;
    text.push('\n');
    match &args.output {
        Some(path) => {
            if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
                fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
            }
            fs::write(path, &text).with_context(|| format!("writing {}", path.display()))?;
            Ok(format!("wrote {} ({} bytes)\n", tilde(path), text.len()))
        }
        None => Ok(text),
    }
}

/// A loaded session, its selected records, and any embedded child sessions.
struct Node {
    session: Session,
    turns: Vec<Turn>,
    dropped: usize,
    branch: Option<String>,
    spawn_ref: Option<String>,
    children: Vec<Node>,
}

impl Node {
    fn into_atif(self) -> serde_json::Value {
        let children: Vec<Child> = self
            .children
            .into_iter()
            .map(|c| {
                let trajectory_id = c.session.meta.display_id();
                let session_id = c.session.meta.id.clone();
                let spawn_ref = c.spawn_ref.clone();
                let trajectory = c.into_atif();
                Child { trajectory_id, session_id, spawn_ref, trajectory }
            })
            .collect();
        atif::to_atif(&self.session, &self.turns, self.dropped, self.branch.as_deref(), children)
    }
}

fn build_node(ctx: &Ctx, catalog: &Catalog, entry: Option<usize>, session: Session, args: &ExportArgs) -> Result<Node> {
    let branches = Branches::of(&session.turns);
    let branch_path: Option<HashSet<String>> =
        super::show::select_branch(branches.as_ref(), args.branch.as_deref(), args.all_branches)?;
    let branch = if args.all_branches {
        None
    } else {
        args.branch.clone().or_else(|| branches.as_ref().map(|b| b.active_leaf().to_string()))
    };

    let mut turns = Vec::new();
    let mut dropped = 0usize;
    for t in &session.turns {
        let keep = !t.aux
            && !matches!(t.role, Role::Event | Role::Custom(_))
            && match (&branch_path, &t.node) {
                (Some(path), Some(node)) => path.contains(&node.id),
                _ => true,
            };
        if keep {
            turns.push(t.clone());
        } else {
            dropped += 1;
        }
    }

    let spawn_ref = session.meta.spawn_ref.clone();
    let mut children = Vec::new();
    if !args.no_subagents
        && let Some(i) = entry
    {
        for &c in &catalog.entries[i].children {
            let m = &catalog.entries[c].meta;
            let adapter = ctx.roots.adapter(m.agent);
            let mut child_session = adapter.load(&m.path)?;
            if m.title.is_some() {
                child_session.meta.title = m.title.clone();
            }
            children.push(build_node(ctx, catalog, Some(c), child_session, args)?);
        }
    }

    Ok(Node { session, turns, dropped, branch, spawn_ref, children })
}
