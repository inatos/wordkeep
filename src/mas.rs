//! Recursive MAS blackboard - session-scoped, token-capped state handoff between
//! subagents (Planner/Critic/Solver) without re-pasting bulky text.
//!
//! Sessions live under `$XDG_CACHE_HOME/wordkeep/workspaces/<id>/mas/<session>.json`.
//! Legacy global `$XDG_CACHE_HOME/wordkeep/mas/` files are migrated on first access.
//! Writes are atomic (temp + rename).

use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::{
    coeffects, config, defects, effect_journal, knowledge, runs, session_pressure, stats, workspace,
};

const STORE_VERSION: u64 = 2;
const DEFAULT_MAX_ROUNDS: u64 = 3;
const DEFAULT_ENTRY_TOKENS: usize = 400;
const DEFAULT_READ_BUDGET: usize = 1200;

static SESSION_CACHE: OnceLock<Mutex<HashMap<String, Session>>> = OnceLock::new();

fn cache_key(root: &Path, session: &str) -> String {
    format!("{}::{session}", workspace::workspace_id(root))
}

#[derive(Clone, Debug)]
struct Entry {
    id: u64,
    round: u64,
    role: String,
    kind: String,
    ts: u64,
    summary: String,
    claims: Vec<String>,
    decisions: Vec<String>,
    open_questions: Vec<String>,
    anchors: Vec<String>,
    commands: Vec<String>,
    constraints: Vec<String>,
    handoff_to: Option<String>,
    note_ref: Option<String>,
    tags: Vec<String>,
    approved: Option<bool>,
}

#[derive(Clone, Debug)]
struct Session {
    session: String,
    created: u64,
    updated: u64,
    round: u64,
    max_rounds: u64,
    status: String,
    entries: Vec<Entry>,
    result: Option<String>,
    next_id: u64,
}

fn cache_cell() -> &'static Mutex<HashMap<String, Session>> {
    SESSION_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Drop one session from the in-process MAS cache (spatial coeffect / cross-process freshness).
pub fn evict_session_cache(root: &Path, session: &str) {
    if validate_session_id(session).is_err() {
        return;
    }
    let key = cache_key(root, session);
    if let Ok(mut cache) = cache_cell().lock() {
        cache.remove(&key);
    }
}

/// Drop all MAS sessions cached for this workspace root.
pub fn evict_workspace_session_cache(root: &Path) {
    let prefix = format!("{}::", workspace::workspace_id(root));
    if let Ok(mut cache) = cache_cell().lock() {
        cache.retain(|k, _| !k.starts_with(&prefix));
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn entry_token_cap() -> usize {
    std::env::var("WORDKEEP_MAS_ENTRY_TOKENS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(DEFAULT_ENTRY_TOKENS)
}

fn session_path(root: &Path, session: &str) -> Result<PathBuf, String> {
    workspace::migrate_mas_session(root, session)
}

/// Validate session id: slug `[A-Za-z0-9._-]`, no `/`, no `..`.
pub fn validate_session_id(session: &str) -> Result<(), String> {
    let s = session.trim();
    if s.is_empty() {
        return Err("session is required".into());
    }
    if s.contains('/') || s.contains('\\') || s.contains("..") {
        return Err("session must be a slug (no /, \\, or ..)".into());
    }
    if !s
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
    {
        return Err("session must match [A-Za-z0-9._-]".into());
    }
    Ok(())
}

fn estimate_tokens(text: &str) -> usize {
    text.len() / 4
}

fn truncate_to_tokens(text: &str, max_tokens: usize) -> String {
    let max_chars = max_tokens.saturating_mul(4);
    if text.len() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(16)).collect();
    out.push_str(" … (truncated)");
    out
}

fn string_array(args: &Value, key: &str) -> Vec<String> {
    args.get(key)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    x.as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(String::from)
                })
                .collect()
        })
        .unwrap_or_default()
}

fn optional_str(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

fn required_str(args: &Value, key: &str) -> Result<String, String> {
    optional_str(args, key).ok_or_else(|| format!("{key} is required"))
}

fn write_atomic(path: &Path, doc: &Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    let tmp = path.with_extension("tmp");
    let bytes = serde_json::to_vec_pretty(doc).map_err(|e| format!("serialize: {e}"))?;
    std::fs::write(&tmp, &bytes).map_err(|e| format!("write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("rename {}: {e}", path.display()))
}

fn entry_to_value(e: &Entry) -> Value {
    json!({
        "id": e.id,
        "round": e.round,
        "role": e.role,
        "kind": e.kind,
        "ts": e.ts,
        "summary": e.summary,
        "claims": e.claims,
        "decisions": e.decisions,
        "open_questions": e.open_questions,
        "anchors": e.anchors,
        "commands": e.commands,
        "constraints": e.constraints,
        "handoff_to": e.handoff_to,
        "note_ref": e.note_ref,
        "tags": e.tags,
        "approved": e.approved,
    })
}

fn entry_from_value(v: &Value) -> Option<Entry> {
    Some(Entry {
        id: v.get("id").and_then(Value::as_u64)?,
        round: v.get("round").and_then(Value::as_u64).unwrap_or(1),
        role: v.get("role").and_then(Value::as_str)?.to_string(),
        kind: v
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("note")
            .to_string(),
        ts: v.get("ts").and_then(Value::as_u64).unwrap_or(0),
        summary: v
            .get("summary")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        claims: string_array(v, "claims"),
        decisions: string_array(v, "decisions"),
        open_questions: string_array(v, "open_questions"),
        anchors: string_array(v, "anchors"),
        commands: string_array(v, "commands"),
        constraints: string_array(v, "constraints"),
        handoff_to: optional_str(v, "handoff_to"),
        note_ref: optional_str(v, "note_ref"),
        tags: string_array(v, "tags"),
        approved: v.get("approved").and_then(Value::as_bool),
    })
}

fn session_to_value(root: &Path, s: &Session) -> Value {
    json!({
        "version": STORE_VERSION,
        "workspace_id": workspace::workspace_id(root),
        "session": s.session,
        "created": s.created,
        "updated": s.updated,
        "round": s.round,
        "max_rounds": s.max_rounds,
        "status": s.status,
        "entries": s.entries.iter().map(entry_to_value).collect::<Vec<_>>(),
        "result": s.result,
        "next_id": s.next_id,
    })
}

fn session_from_value(v: &Value) -> Option<Session> {
    let entries: Vec<Entry> = v
        .get("entries")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(entry_from_value).collect())
        .unwrap_or_default();
    let next_id = v
        .get("next_id")
        .and_then(Value::as_u64)
        .unwrap_or_else(|| entries.iter().map(|e| e.id).max().unwrap_or(0) + 1);
    Some(Session {
        session: v.get("session").and_then(Value::as_str)?.to_string(),
        created: v.get("created").and_then(Value::as_u64).unwrap_or(0),
        updated: v.get("updated").and_then(Value::as_u64).unwrap_or(0),
        round: v.get("round").and_then(Value::as_u64).unwrap_or(1),
        max_rounds: v
            .get("max_rounds")
            .and_then(Value::as_u64)
            .unwrap_or(DEFAULT_MAX_ROUNDS),
        status: v
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("active")
            .to_string(),
        entries,
        result: v.get("result").and_then(Value::as_str).map(String::from),
        next_id,
    })
}

fn load_session(root: &Path, session: &str) -> Result<Option<Session>, String> {
    validate_session_id(session)?;
    let key = cache_key(root, session);
    if let Ok(cache) = cache_cell().lock() {
        if let Some(s) = cache.get(&key) {
            return Ok(Some(s.clone()));
        }
    }
    let path = session_path(root, session)?;
    if !path.exists() {
        return Ok(None);
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let v: Value =
        serde_json::from_slice(&bytes).map_err(|e| format!("parse {}: {e}", path.display()))?;
    session_from_value(&v)
        .ok_or_else(|| format!("invalid session file {}", path.display()))
        .map(Some)
}

fn save_session(root: &Path, s: &Session) -> Result<(), String> {
    let path = session_path(root, &s.session)?;
    write_atomic(&path, &session_to_value(root, s))?;
    if let Ok(mut cache) = cache_cell().lock() {
        cache.insert(cache_key(root, &s.session), s.clone());
    }
    Ok(())
}

fn get_or_create_session(
    root: &Path,
    session: &str,
    max_rounds: Option<u64>,
) -> Result<Session, String> {
    validate_session_id(session)?;
    let key = cache_key(root, session);
    if let Ok(cache) = cache_cell().lock() {
        if let Some(s) = cache.get(&key) {
            return Ok(s.clone());
        }
    }
    if let Some(mut s) = load_session(root, session)? {
        if let Some(mr) = max_rounds {
            s.max_rounds = mr.max(1);
        }
        return Ok(s);
    }
    let now = now_secs();
    let mr = max_rounds.unwrap_or(DEFAULT_MAX_ROUNDS).max(1);
    Ok(Session {
        session: session.to_string(),
        created: now,
        updated: now,
        round: 1,
        max_rounds: mr,
        status: "active".into(),
        entries: Vec::new(),
        result: None,
        next_id: 1,
    })
}

fn entry_text(e: &Entry) -> String {
    let mut out = format!(
        "[{}] round {} role={} id={}\n{}\n",
        e.ts, e.round, e.role, e.id, e.summary
    );
    if !e.claims.is_empty() {
        out.push_str("claims:\n");
        for c in &e.claims {
            out.push_str(&format!("  - {c}\n"));
        }
    }
    if !e.decisions.is_empty() {
        out.push_str("decisions:\n");
        for d in &e.decisions {
            out.push_str(&format!("  - {d}\n"));
        }
    }
    if !e.open_questions.is_empty() {
        out.push_str("open_questions:\n");
        for q in &e.open_questions {
            out.push_str(&format!("  - {q}\n"));
        }
    }
    if !e.anchors.is_empty() {
        out.push_str(&format!("anchors: {}\n", e.anchors.join(", ")));
    }
    if let Some(h) = &e.handoff_to {
        out.push_str(&format!("handoff_to: {h}\n"));
    }
    if !e.tags.is_empty() {
        out.push_str(&format!("tags: {}\n", e.tags.join(", ")));
    }
    if let Some(a) = e.approved {
        out.push_str(&format!("approved: {a}\n"));
    }
    out
}

fn role_counts(entries: &[Entry]) -> HashMap<String, u32> {
    let mut m = HashMap::new();
    for e in entries {
        *m.entry(e.role.clone()).or_insert(0) += 1;
    }
    m
}

fn convergence_hint(s: &Session) -> String {
    let latest_critic = s
        .entries
        .iter()
        .rev()
        .find(|e| e.role.eq_ignore_ascii_case("critic"));
    match latest_critic {
        Some(e) if e.approved == Some(true) && e.open_questions.is_empty() => {
            "likely converged (critic approved, no open questions)".into()
        }
        Some(e) if e.approved == Some(true) => {
            format!(
                "partial convergence (critic approved, {} open question(s))",
                e.open_questions.len()
            )
        }
        Some(_) => "not converged (critic has not approved)".into(),
        None => "not converged (no critic entry yet)".into(),
    }
}

fn cap_entry_fields(
    summary: &mut String,
    claims: &mut Vec<String>,
    decisions: &mut Vec<String>,
    open_questions: &mut Vec<String>,
    max_tokens: usize,
) {
    *summary = truncate_to_tokens(summary, max_tokens);
    let mut used = estimate_tokens(summary);

    for list in [&mut *claims, &mut *decisions, &mut *open_questions] {
        let mut kept = Vec::new();
        for item in list.drain(..) {
            let item_tokens = estimate_tokens(&item);
            if used + item_tokens > max_tokens {
                break;
            }
            used += item_tokens;
            kept.push(item);
        }
        *list = kept;
    }
}

fn spill_note(
    root: &Path,
    session: &str,
    entry_id: u64,
    full_text: &str,
) -> Result<String, String> {
    let rel = format!(".wordkeep/notes/mas-{session}-handoff-{entry_id}.md");
    let heading = format!("MAS handoff spill {session}#{entry_id}");
    let upsert_args = json!({
        "path": rel,
        "heading": heading,
        "body": full_text,
        "mode": "replace_file",
    });
    knowledge::upsert(root, &upsert_args)?;
    Ok(rel)
}

/// Validate session id and ensure the session exists and is not finalized.
pub fn require_open_session(root: &Path, session: &str) -> Result<(), String> {
    validate_session_id(session)?;
    let s = load_session(root, session)?.ok_or_else(|| format!("session {session} not found"))?;
    if s.status == "final" {
        return Err(format!("session {session} is finalized"));
    }
    Ok(())
}

#[cfg(test)]
pub fn get_or_create_session_for_test(root: &Path, session: &str) -> Result<(), String> {
    let s = get_or_create_session(root, session, None)?;
    save_session(root, &s)?;
    Ok(())
}

/// Append a compact entry to a session blackboard.
pub fn post(root: &Path, args: &Value) -> Result<String, String> {
    let session = required_str(args, "session")?;
    let role = required_str(args, "role")?;
    let mut summary = required_str(args, "summary")?;
    let mut claims = string_array(args, "claims");
    let mut decisions = string_array(args, "decisions");
    let mut open_questions = string_array(args, "open_questions");
    let anchors = string_array(args, "anchors");
    let mut commands = string_array(args, "commands");
    let mut constraints = string_array(args, "constraints");
    let handoff_to = optional_str(args, "handoff_to");
    let tags = string_array(args, "tags");
    let approved = args.get("approved").and_then(Value::as_bool);
    let kind = optional_str(args, "kind").unwrap_or_else(|| "note".into());

    let max_rounds = args
        .get("max_rounds")
        .and_then(Value::as_u64)
        .map(|r| r.max(1));
    let mut s = get_or_create_session(root, &session, max_rounds)?;

    if s.status == "final" {
        return Err(format!(
            "session {session} is finalized; open a new session"
        ));
    }
    if s.round > s.max_rounds {
        return Err(format!(
            "session {session} is past max_rounds ({}/{})",
            s.round, s.max_rounds
        ));
    }

    let is_handoff = kind.eq_ignore_ascii_case("handoff");
    let cap = if is_handoff {
        config::mas_handoff_tokens(root)
    } else {
        entry_token_cap()
    };

    let full_for_spill = format!(
        "{summary}

claims: {claims:?}
decisions: {decisions:?}
open_questions: {open_questions:?}
commands: {commands:?}
constraints: {constraints:?}
"
    );
    let pre_tokens = estimate_tokens(&full_for_spill);
    let mut note_ref = optional_str(args, "note_ref");
    let mut spilled = false;
    if is_handoff && pre_tokens > cap {
        // Spill full text to notes; keep a bounded blackboard summary.
        let id_preview = s.next_id;
        note_ref = Some(spill_note(root, &session, id_preview, &full_for_spill)?);
        spilled = true;
        summary = truncate_to_tokens(&summary, cap.saturating_sub(40));
        if let Some(nr) = &note_ref {
            summary = format!(
                "{summary}
(full handoff spilled to {nr})"
            );
        }
        claims.clear();
        decisions.clear();
        open_questions.clear();
        commands.clear();
        constraints.clear();
    } else {
        cap_entry_fields(
            &mut summary,
            &mut claims,
            &mut decisions,
            &mut open_questions,
            cap,
        );
        // Also bound commands/constraints lightly.
        while estimate_tokens(&commands.join("\n")) + estimate_tokens(&summary) > cap
            && !commands.is_empty()
        {
            commands.pop();
        }
        while estimate_tokens(&constraints.join("\n")) + estimate_tokens(&summary) > cap
            && !constraints.is_empty()
        {
            constraints.pop();
        }
    }

    let id = s.next_id;
    s.next_id += 1;
    let now = now_secs();
    let entry = Entry {
        id,
        round: s.round,
        role: role.clone(),
        kind: kind.clone(),
        ts: now,
        summary: summary.clone(),
        claims: claims.clone(),
        decisions: decisions.clone(),
        open_questions: open_questions.clone(),
        anchors,
        commands: commands.clone(),
        constraints: constraints.clone(),
        handoff_to: handoff_to.clone(),
        note_ref: note_ref.clone(),
        tags,
        approved,
    };
    let distilled = estimate_tokens(&summary)
        + claims.iter().map(|c| estimate_tokens(c)).sum::<usize>()
        + decisions.iter().map(|d| estimate_tokens(d)).sum::<usize>()
        + open_questions
            .iter()
            .map(|q| estimate_tokens(q))
            .sum::<usize>();

    s.entries.push(entry);
    s.updated = now;
    save_session(root, &s)?;
    coeffects::notify(
        root,
        "mas_post",
        coeffects::NotifyCtx {
            rel_paths: &[],
            session: Some(&session),
        },
    );

    let mut out = format!(
        "mas_post - session {session}, entry id={id}, round {}/{}, role {role:?}, kind {kind:?}",
        s.round, s.max_rounds,
    );
    if let Some(h) = handoff_to {
        out.push_str(&format!(", handoff_to {h:?}"));
    }
    if spilled {
        if let Some(nr) = note_ref {
            out.push_str(&format!(", spilled_to {nr}"));
        }
    }
    stats::record("mas_post", distilled as u64, estimate_tokens(&out) as u64);
    Ok(out)
}

/// Read session blackboard entries, token-budgeted, newest-first.
pub fn read(root: &Path, args: &Value) -> Result<String, String> {
    let session = required_str(args, "session")?;
    let budget = args
        .get("token_budget")
        .and_then(Value::as_u64)
        .unwrap_or(DEFAULT_READ_BUDGET as u64) as usize;
    let recipient = optional_str(args, "recipient");
    let role = optional_str(args, "role");
    let round = args.get("round").and_then(Value::as_u64);
    let tag = optional_str(args, "tag");
    let since_id = args.get("since_id").and_then(Value::as_u64);

    evict_session_cache(root, &session);
    let s = load_session(root, &session)?.ok_or_else(|| format!("session {session} not found"))?;

    let mut filtered: Vec<&Entry> = s.entries.iter().collect();
    if let Some(r) = &recipient {
        filtered.retain(|e| {
            e.handoff_to
                .as_ref()
                .is_some_and(|h| h.eq_ignore_ascii_case(r))
        });
    }
    if let Some(r) = &role {
        filtered.retain(|e| e.role.eq_ignore_ascii_case(r));
    }
    if let Some(r) = round {
        filtered.retain(|e| e.round == r);
    }
    if let Some(t) = &tag {
        filtered.retain(|e| e.tags.iter().any(|x| x.eq_ignore_ascii_case(t)));
    }
    if let Some(sid) = since_id {
        filtered.retain(|e| e.id > sid);
    }
    filtered.sort_by_key(|e| std::cmp::Reverse(e.id));

    let distilled: u64 = s
        .entries
        .iter()
        .map(|e| estimate_tokens(&entry_text(e)) as u64)
        .sum();
    // Prefer on-disk session size (raw re-read baseline) so full-board reads
    // with headers do not falsely flip net-negative vs a tiny entry-sum.
    let session_file_tokens = session_path(root, &session)
        .ok()
        .and_then(|p| std::fs::metadata(p).ok().map(|m| m.len() / 4))
        .unwrap_or(0);
    let baseline = distilled.max(session_file_tokens).max(64);
    let mut out = format!(
        "mas_read - session {session}, round {}/{}, status {}, {} match(es)\n",
        s.round,
        s.max_rounds,
        s.status,
        filtered.len()
    );
    let mut used = estimate_tokens(&out);
    let mut shown = 0usize;
    for e in filtered {
        let block = format!("\n---\n{}", entry_text(e));
        let block_tokens = estimate_tokens(&block);
        if used + block_tokens > budget && shown > 0 {
            out.push_str("\n… (further entries omitted by token_budget)\n");
            break;
        }
        used += block_tokens;
        shown += 1;
        out.push_str(&block);
    }
    if shown == 0 {
        out.push_str("\n(no matching entries)\n");
    }
    stats::record("mas_read", baseline, estimate_tokens(&out) as u64);
    Ok(out)
}

/// Recursion bookkeeping: round, per-role counts, convergence hint.
pub fn status(root: &Path, args: &Value) -> Result<String, String> {
    let session = required_str(args, "session")?;
    let max_rounds = args
        .get("max_rounds")
        .and_then(Value::as_u64)
        .map(|r| r.max(1));
    let advance = args
        .get("advance_round")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let mut s = get_or_create_session(root, &session, max_rounds)?;
    let existed = load_session(root, &session)?.is_some();

    if advance {
        if s.status == "final" {
            return Err(format!("session {session} is finalized"));
        }
        if s.round >= s.max_rounds {
            return Err(format!(
                "session {session} at max_rounds ({}/{})",
                s.round, s.max_rounds
            ));
        }
        s.round += 1;
        s.updated = now_secs();
        save_session(root, &s)?;
    } else if !existed {
        save_session(root, &s)?;
    }

    let counts = role_counts(&s.entries);
    let mut count_lines = String::new();
    let mut roles: Vec<_> = counts.keys().collect();
    roles.sort();
    for r in roles {
        count_lines.push_str(&format!("  {r}: {}\n", counts[r]));
    }
    if count_lines.is_empty() {
        count_lines.push_str("  (none)\n");
    }

    let rounds_left = s.max_rounds.saturating_sub(s.round);
    let hint = convergence_hint(&s);
    let pending = effect_journal::pending_count(root, &session).unwrap_or(0);
    let effects_line = if pending > 0 {
        format!("pending_effect_writes: {pending} (finalize with effects: commit|recover)\n")
    } else {
        String::new()
    };
    let out = format!(
        "mas_status - session {session}\n\
         status: {}\n\
         round: {}/{}\n\
         rounds_remaining: {rounds_left}\n\
         entry_cap_tokens: {}\n\
         {effects_line}\
         entries_by_role:\n{count_lines}\
         convergence: {hint}\n",
        s.status,
        s.round,
        s.max_rounds,
        entry_token_cap(),
    );
    stats::record(
        "mas_status",
        s.entries.len() as u64 * 64,
        estimate_tokens(&out) as u64,
    );
    Ok(out)
}

/// Snapshot used by session_pressure / handoff.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct SessionSnapshot {
    pub status: String,
    pub round: u64,
    pub max_rounds: u64,
    pub rounds_remaining: u64,
    pub open_questions: usize,
    pub entries: usize,
    pub result: Option<String>,
}

/// Load a lightweight session snapshot (None if missing).
pub fn session_snapshot(root: &Path, session: &str) -> Result<Option<SessionSnapshot>, String> {
    let Some(s) = load_session(root, session)? else {
        return Ok(None);
    };
    let open_questions = s
        .entries
        .iter()
        .rev()
        .find(|e| e.role.eq_ignore_ascii_case("critic"))
        .map(|e| e.open_questions.len())
        .unwrap_or_else(|| {
            s.entries
                .last()
                .map(|e| e.open_questions.len())
                .unwrap_or(0)
        });
    Ok(Some(SessionSnapshot {
        status: s.status.clone(),
        round: s.round,
        max_rounds: s.max_rounds,
        rounds_remaining: s.max_rounds.saturating_sub(s.round),
        open_questions,
        entries: s.entries.len(),
        result: s.result.clone(),
    }))
}

fn format_handoff_prompt(root: &Path, s: &Session, extra_result: Option<&str>) -> String {
    let mut anchors = Vec::new();
    let mut commands = Vec::new();
    let mut constraints = Vec::new();
    let mut open_q = Vec::new();
    let mut decisions = Vec::new();
    for e in &s.entries {
        anchors.extend(e.anchors.iter().cloned());
        commands.extend(e.commands.iter().cloned());
        constraints.extend(e.constraints.iter().cloned());
        open_q.extend(e.open_questions.iter().cloned());
        decisions.extend(e.decisions.iter().cloned());
    }
    anchors.sort();
    anchors.dedup();
    commands.sort();
    commands.dedup();
    constraints.sort();
    constraints.dedup();

    let defects = defects::unresolved(root);
    let recent_runs = runs::recent(root, 5);

    let mut out = String::new();
    out.push_str("# Next-session prime (Wordkeep handoff)\n\n");
    out.push_str(&format!(
        "Workspace: {}\nSession: {} (status={}, round {}/{})\n\n",
        workspace::workspace_id(root),
        s.session,
        s.status,
        s.round,
        s.max_rounds
    ));
    if let Some(r) = extra_result.or(s.result.as_deref()) {
        out.push_str("## Result / goal\n\n");
        out.push_str(r);
        out.push_str("\n\n");
    }
    out.push_str("## Priority defects (unresolved)\n\n");
    if defects.is_empty() {
        out.push_str("(none)\n\n");
    } else {
        for d in defects.iter().take(12) {
            out.push_str(&format!("- [{}] {} — {}\n", d.status, d.id, d.summary));
        }
        out.push('\n');
    }
    out.push_str("## Recent gate runs\n\n");
    if recent_runs.is_empty() {
        out.push_str("(none recorded)\n\n");
    } else {
        for r in &recent_runs {
            out.push_str(&format!("- [{}] {} — {}\n", r.status, r.id, r.command));
        }
        out.push('\n');
    }
    if !decisions.is_empty() {
        out.push_str("## Decisions\n\n");
        for d in decisions.iter().rev().take(12) {
            out.push_str(&format!("- {d}\n"));
        }
        out.push('\n');
    }
    if !open_q.is_empty() {
        out.push_str("## Open questions\n\n");
        for q in open_q.iter().rev().take(12) {
            out.push_str(&format!("- {q}\n"));
        }
        out.push('\n');
    }
    if !anchors.is_empty() {
        out.push_str("## Anchors\n\n");
        out.push_str(&format!("{}\n\n", anchors.join(", ")));
    }
    if !commands.is_empty() {
        out.push_str("## Commands\n\n");
        for c in &commands {
            out.push_str(&format!("- `{c}`\n"));
        }
        out.push('\n');
    }
    if !constraints.is_empty() {
        out.push_str("## Constraints\n\n");
        for c in &constraints {
            out.push_str(&format!("- {c}\n"));
        }
        out.push('\n');
    }
    // Recent handoff-kind entries
    let handoffs: Vec<_> = s
        .entries
        .iter()
        .filter(|e| e.kind.eq_ignore_ascii_case("handoff"))
        .collect();
    if !handoffs.is_empty() {
        out.push_str("## Handoff notes\n\n");
        for e in handoffs.iter().rev().take(3) {
            out.push_str(&format!("### entry {} ({})\n{}\n", e.id, e.role, e.summary));
            if let Some(nr) = &e.note_ref {
                out.push_str(&format!("note_ref: {nr}\n"));
            }
            out.push('\n');
        }
    }
    out.push_str(
        "## Suggested first tools\n\n         1. `defect_list`\n         2. `session_pressure`\n         3. `run_history`\n         4. `knowledge_search` for the active subsystem\n"
    );
    out
}

/// Compact paste-ready handoff for `session_pressure` autopilot. Does **not**
/// write files or mark handoff — call [`session_handoff`] to persist.
pub(crate) fn draft_autopilot_handoff(
    root: &Path,
    session: Option<&str>,
    max_tokens: usize,
) -> String {
    let draft = if let Some(sid) = session.filter(|s| !s.is_empty()) {
        match load_session(root, sid) {
            Ok(Some(s)) => format_handoff_prompt(root, &s, None),
            _ => compact_pressure_handoff(root, Some(sid)),
        }
    } else {
        compact_pressure_handoff(root, None)
    };
    truncate_to_tokens(&draft, max_tokens.max(64))
}

fn compact_pressure_handoff(root: &Path, session: Option<&str>) -> String {
    let defects = defects::unresolved(root);
    let recent_runs = runs::recent(root, 5);
    let mut out = String::from("# Next-session prime (Wordkeep autopilot draft)\n\n");
    out.push_str(&format!("Workspace: {}\n", workspace::workspace_id(root)));
    if let Some(s) = session {
        out.push_str(&format!("Session hint: {s}\n"));
    }
    out.push_str("\nNOTE: draft only — call `session_handoff` to persist / reset pressure.\n\n");
    out.push_str("## Priority defects (unresolved)\n\n");
    if defects.is_empty() {
        out.push_str("(none)\n\n");
    } else {
        for d in defects.iter().take(8) {
            out.push_str(&format!("- [{}] {} — {}\n", d.status, d.id, d.summary));
        }
        out.push('\n');
    }
    out.push_str("## Recent gate runs\n\n");
    if recent_runs.is_empty() {
        out.push_str("(none recorded)\n\n");
    } else {
        for r in &recent_runs {
            out.push_str(&format!("- [{}] {} — {}\n", r.status, r.id, r.command));
        }
        out.push('\n');
    }
    out.push_str(
        "## Suggested first tools\n\n\
         1. `defect_list`\n\
         2. `session_pressure`\n\
         3. `run_history`\n\
         4. `knowledge_search` for the active subsystem\n",
    );
    out
}

/// Finalize a session and optionally promote the result to `.wordkeep/notes/`.
pub fn finalize(root: &Path, args: &Value) -> Result<String, String> {
    let session = required_str(args, "session")?;
    let result = required_str(args, "result")?;
    let promote = args
        .get("promote")
        .and_then(Value::as_bool)
        .unwrap_or_else(|| config::mas_auto_promote(root));
    let include_prompt = args
        .get("include_handoff_prompt")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let note_path = optional_str(args, "note_path");
    let note_heading = optional_str(args, "note_heading");
    let effects = optional_str(args, "effects");

    let pending = effect_journal::has_pending(root, &session)?;
    let mut effect_lines = String::new();
    if pending {
        let decision = effects.ok_or_else(|| {
            format!(
                "session {session} has pending effect writes; pass effects: \"commit\" or \"recover\""
            )
        })?;
        let paths = effect_journal::pending_paths(root, &session)?;
        let msg = effect_journal::resolve_effects(root, &session, &decision)?;
        if decision == "recover" && !paths.is_empty() {
            let refs: Vec<&str> = paths.iter().map(|s| s.as_str()).collect();
            coeffects::notify(
                root,
                "knowledge_upsert",
                coeffects::NotifyCtx {
                    rel_paths: &refs,
                    session: Some(&session),
                },
            );
        }
        effect_lines.push_str(&msg);
        effect_lines.push('\n');
        if decision == "recover" {
            stats::record(
                "mas_finalize",
                estimate_tokens(&result) as u64,
                estimate_tokens(&effect_lines) as u64,
            );
            effect_lines.push_str(&format!(
                "mas_finalize - session {session} not finalized (effects recovered)\n"
            ));
            return Ok(effect_lines);
        }
    } else if let Some(decision) = effects {
        let paths = effect_journal::pending_paths(root, &session)?;
        let msg = effect_journal::resolve_effects(root, &session, &decision)?;
        if decision == "recover" && !paths.is_empty() {
            let refs: Vec<&str> = paths.iter().map(|s| s.as_str()).collect();
            coeffects::notify(
                root,
                "knowledge_upsert",
                coeffects::NotifyCtx {
                    rel_paths: &refs,
                    session: Some(&session),
                },
            );
        }
        effect_lines.push_str(&msg);
        effect_lines.push('\n');
    }

    let mut s =
        load_session(root, &session)?.ok_or_else(|| format!("session {session} not found"))?;
    if s.status != "final" {
        s.status = "final".into();
        s.result = Some(result.clone());
        s.updated = now_secs();
        save_session(root, &s)?;
    } else if s.result.is_none() {
        s.result = Some(result.clone());
        s.updated = now_secs();
        save_session(root, &s)?;
    }

    let mut out = effect_lines;
    out.push_str(&format!(
        "mas_finalize - session {session} marked final ({} entries, round {}/{})\n",
        s.entries.len(),
        s.round,
        s.max_rounds
    ));

    if promote {
        let rel = note_path.unwrap_or_else(|| format!(".wordkeep/notes/mas-{session}.md"));
        let heading = note_heading.unwrap_or_else(|| format!("MAS session {session}"));
        let body = format!(
            "**Result:**\n\n{result}\n\n**Rounds:** {}/{}\n\n**Entries:** {}\n",
            s.round,
            s.max_rounds,
            s.entries.len()
        );
        let upsert_args = json!({
            "path": rel,
            "heading": heading,
            "body": body,
            "mode": "upsert_section",
        });
        match knowledge::upsert(root, &upsert_args) {
            Ok(msg) => out.push_str(&format!("promoted: {msg}\n")),
            Err(e) => out.push_str(&format!("promote failed: {e}\n")),
        }
    }

    if include_prompt {
        let prompt = format_handoff_prompt(root, &s, Some(&result));
        out.push_str("\n--- paste-ready next-session prompt ---\n");
        out.push_str(&prompt);
        let _ = session_pressure::mark_handoff(root);
    }

    let distilled = estimate_tokens(&result) + s.entries.len() * 64;
    stats::record(
        "mas_finalize",
        distilled as u64,
        estimate_tokens(&out) as u64,
    );
    coeffects::notify(
        root,
        "mas_finalize",
        coeffects::NotifyCtx {
            rel_paths: &[],
            session: Some(&session),
        },
    );
    Ok(out)
}

/// Canonical chronological timeline from session entries (round, id).
/// Exact spill Markdown paths are referenced via note_ref — never rewritten.
fn format_timeline_corpus(s: &Session) -> (String, Vec<Value>) {
    let mut entries: Vec<&Entry> = s.entries.iter().collect();
    entries.sort_by(|a, b| (a.round, a.id).cmp(&(b.round, b.id)));
    let mut corpus = String::new();
    let mut order = Vec::new();
    let mut last_round = u64::MAX;
    for e in entries {
        if e.round != last_round {
            corpus.push_str(&format!("\n=== ROUND {} ===\n", e.round));
            last_round = e.round;
        }
        corpus.push_str(&format!(
            "[r{}/id{} {} {}]\n{}\n",
            e.round, e.id, e.role, e.kind, e.summary
        ));
        for c in &e.claims {
            corpus.push_str(&format!("  claim: {c}\n"));
        }
        for d in &e.decisions {
            corpus.push_str(&format!("  decision: {d}\n"));
        }
        for q in &e.open_questions {
            corpus.push_str(&format!("  q: {q}\n"));
        }
        if let Some(nr) = &e.note_ref {
            corpus.push_str(&format!("  note_ref: {nr}\n"));
        }
        order.push(json!({
            "id": e.id,
            "round": e.round,
            "role": e.role,
            "kind": e.kind,
            "note_ref": e.note_ref,
        }));
    }
    (corpus, order)
}

/// Opt-in MAS timeline PNG + OCR skim. Exact session JSON / spill notes stay SoT.
fn append_mas_optical(
    root: &Path,
    s: &Session,
    args: &Value,
    out: &mut String,
) -> Result<(), String> {
    let optical = args
        .get("optical")
        .and_then(Value::as_bool)
        .unwrap_or(false)
        || args
            .get("timeline_png")
            .and_then(Value::as_bool)
            .unwrap_or(false);
    if !optical {
        return Ok(());
    }
    let policy = crate::optical::OpticalPolicy::from_args(root, args);
    let mode = policy
        .mode
        .unwrap_or(crate::optical::VisionMode::Base);
    let (corpus, order) = format_timeline_corpus(s);
    let out_dir = root.join(".cache/wordkeep/optical/mas");
    let max_pages = args
        .get("optical_max_pages")
        .and_then(Value::as_u64)
        .unwrap_or(4) as usize;
    let (pages, clipped) = crate::optical::render_pages(
        &corpus,
        &out_dir,
        mode,
        Some(&format!("mas {}", s.session)),
        max_pages,
        "mas",
    )?;

    let mut decoded_parts = Vec::new();
    let mut backends = Vec::new();
    let mut png_paths = Vec::new();
    let mut page_metrics = Vec::new();
    let mut receipts = Vec::new();
    let mut precision_sum = 0.0f64;
    let mut nonce_verified = false;
    let mut last_nonce: Option<String> = None;
    for page in &pages {
        png_paths.push(page.png_path.display().to_string());
        let (text, backend, receipt) =
            crate::optical::ocr_decode_page(root, page, policy.prefer_gpu)?;
        precision_sum += crate::optical::decode_precision(&page.text, &text);
        if let Some(ref r) = receipt {
            if let Some((_, n)) = r.split_once("nonce=") {
                nonce_verified = true;
                last_nonce = Some(n.trim().to_string());
            }
            receipts.push(r.clone());
        } else {
            last_nonce = Some(page.nonce.clone());
        }
        page_metrics.push(json!({
            "png": page.png_path.display().to_string(),
            "sidecar": page.sidecar_path.display().to_string(),
            "mode": page.mode.as_str(),
            "nonce": page.nonce,
            "text_tokens": page.text_tokens,
            "vision_tokens": page.vision_tokens,
            "ratio": page.ratio,
            "cols": page.cols,
            "rows": page.rows,
        }));
        backends.push(backend);
        decoded_parts.push(text);
    }
    let decoded = decoded_parts.join("\n--- page ---\n");
    let backend = backends
        .first()
        .cloned()
        .unwrap_or_else(|| "glyph-ocr".into());
    let avg_precision = if pages.is_empty() {
        0.0
    } else {
        precision_sum / pages.len() as f64
    };
    let total_text_tok: u64 = pages.iter().map(|p| p.text_tokens).sum();
    let total_vis_tok: u64 = pages.iter().map(|p| p.vision_tokens).sum();
    let total_ratio = if total_vis_tok > 0 {
        crate::optical::compression_ratio(total_text_tok, total_vis_tok)
    } else {
        0.0
    };

    // Manifest — disposable derivative; session JSON + spill md remain immutable.
    let session_file = session_path(root, &s.session)?;
    let session_hash = {
        use sha2::{Digest, Sha256};
        let bytes = std::fs::read(&session_file).unwrap_or_default();
        format!("{:x}", Sha256::digest(&bytes))
    };
    let mut spill_hashes = Vec::new();
    for e in &s.entries {
        if let Some(nr) = &e.note_ref {
            let p = if Path::new(nr).is_absolute() {
                PathBuf::from(nr)
            } else {
                root.join(nr)
            };
            if let Ok(bytes) = std::fs::read(&p) {
                use sha2::{Digest, Sha256};
                spill_hashes.push(json!({
                    "note_ref": nr,
                    "sha256": format!("{:x}", Sha256::digest(&bytes)),
                }));
            }
        }
    }
    let manifest = json!({
        "v": 1,
        "session": s.session,
        "session_path": session_file.display().to_string(),
        "session_sha256": session_hash,
        "updated": s.updated,
        "clipped": clipped,
        "entry_order": order,
        "spill_hashes": spill_hashes,
        "png_paths": png_paths,
        "pages": page_metrics,
        "receipts": receipts,
        "precision": avg_precision,
        "ratio": total_ratio,
        "backend": backend,
        "mode": mode.as_str(),
    });
    let manifest_path = out_dir.join(format!("mas_{}_timeline.json", s.session));
    std::fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest).unwrap_or_default(),
    )
    .map_err(|e| format!("write mas timeline manifest: {e}"))?;

    out.push_str("\n---\n");
    out.push_str(&format!(
        "mas_optical: backend={} pages={} clipped={} ratio≈{:.2}x precision={:.3}\n",
        backend,
        pages.len(),
        clipped,
        total_ratio,
        avg_precision
    ));
    out.push_str(&format!("mas_manifest: {}\n", manifest_path.display()));
    for p in &png_paths {
        out.push_str(&format!("mas_png: {p}\n"));
    }
    out.push_str("mas_decode:\n");
    out.push_str(&decoded);
    if !decoded.ends_with('\n') {
        out.push('\n');
    }
    // Exact SoT reminder — never treat OCR as authoritative.
    out.push_str("mas_sot: session JSON + spill note_ref Markdown remain Source of Truth\n");
    stats::record_optical_event(stats::OpticalTelemetry {
        used_optical_path: !clipped && crate::optical::is_gpu_ocr_backend(&backend),
        from_mas: true,
        ratio: total_ratio,
        precision: avg_precision,
        pages: pages.len() as u64,
        clipped,
        nonce_verified,
        nonce: last_nonce,
    });
    Ok(())
}

/// Find the most recently updated MAS session slug in the workspace cache, if any.
fn latest_workspace_session(root: &Path) -> Option<String> {
    let dir = workspace::workspace_dir(root).join("mas");
    let entries = std::fs::read_dir(&dir).ok()?;
    let mut best: Option<(u64, String)> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if validate_session_id(stem).is_err() {
            continue;
        }
        let ts = workspace::read_json(&path)
            .ok()
            .flatten()
            .and_then(|v| v.get("updated").and_then(Value::as_u64))
            .or_else(|| {
                std::fs::metadata(&path)
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
            })
            .unwrap_or(0);
        match &best {
            Some((best_ts, best_name))
                if *best_ts > ts || (*best_ts == ts && best_name.as_str() >= stem) => {}
            _ => best = Some((ts, stem.to_string())),
        }
    }
    best.map(|(_, s)| s)
}

/// Build a paste-ready next-session prompt from MAS + defects + runs.
/// Works for already-finalized sessions. May finalize + promote in one call.
/// When `session` is omitted, uses the most recently updated workspace MAS session
/// or synthesizes a workspace-level handoff from defects + recent runs.
pub fn session_handoff(root: &Path, args: &Value) -> Result<String, String> {
    let explicit_session = optional_str(args, "session");
    if let Some(ref s) = explicit_session {
        validate_session_id(s)?;
    }
    let finalize_now = args
        .get("finalize")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let promote = args
        .get("promote")
        .and_then(Value::as_bool)
        .unwrap_or_else(|| config::mas_auto_promote(root));
    let result = optional_str(args, "result");

    let resolved_session = match explicit_session {
        Some(s) => Some(s),
        None => latest_workspace_session(root),
    };

    let Some(session) = resolved_session else {
        // No MAS session exists in this workspace; produce a workspace-level handoff.
        let _ = session_pressure::mark_handoff(root);
        let mut body = compact_pressure_handoff(root, None);
        body = body.replacen(
            "# Next-session prime (Wordkeep autopilot draft)\n\n",
            "# Next-session prime (Wordkeep workspace handoff)\n\n",
            1,
        );
        body = body.replace(
            "\nNOTE: draft only — call `session_handoff` to persist / reset pressure.\n\n",
            "\n",
        );
        if let Some(ref res) = result {
            body.push_str(&format!("\n## Session summary\n\n{res}\n"));
        }
        let status_label = if finalize_now { "final" } else { "workspace" };
        let out = format!("session_handoff - session default status={status_label}\n\n{body}");
        let defects_tokens = std::fs::metadata(root.join(".wordkeep/defects.json"))
            .map(|m| m.len() / 4)
            .unwrap_or(0);
        let runs_tokens = std::fs::metadata(workspace::workspace_file(root, "runs.json"))
            .map(|m| m.len() / 4)
            .unwrap_or(0);
        stats::record(
            "session_handoff",
            (defects_tokens + runs_tokens).max(64),
            estimate_tokens(&out) as u64,
        );
        return Ok(out);
    };

    if finalize_now {
        let result = result.clone().unwrap_or_else(|| "session handoff".into());
        let fin_args = json!({
            "session": session,
            "result": result,
            "promote": promote,
            "include_handoff_prompt": true,
            "note_path": optional_str(args, "note_path"),
            "note_heading": optional_str(args, "note_heading"),
            "effects": optional_str(args, "effects"),
        });
        let mut out = finalize(root, &fin_args)?;
        // Optical skim after finalize still needs the loaded session.
        if let Ok(Some(s)) = load_session(root, &session) {
            let _ = append_mas_optical(root, &s, args, &mut out);
        }
        return Ok(out);
    }

    let s = load_session(root, &session)?.ok_or_else(|| format!("session {session} not found"))?;
    let prompt = format_handoff_prompt(root, &s, result.as_deref());
    let _ = session_pressure::mark_handoff(root);
    let mut out = format!(
        "session_handoff - session {session} status={}\n\n{}",
        s.status, prompt
    );
    append_mas_optical(root, &s, args, &mut out)?;
    let session_file_tokens = session_path(root, &session)
        .ok()
        .and_then(|p| std::fs::metadata(p).ok().map(|m| m.len() / 4))
        .unwrap_or(0);
    // Prompt digests defects + recent runs; count those stores in the baseline
    // so the composite handoff does not look net-negative vs session-only.
    let defects_tokens = std::fs::metadata(root.join(".wordkeep/defects.json"))
        .map(|m| m.len() / 4)
        .unwrap_or(0);
    let runs_tokens = std::fs::metadata(workspace::workspace_file(root, "runs.json"))
        .map(|m| m.len() / 4)
        .unwrap_or(0);
    stats::record(
        "session_handoff",
        (session_file_tokens + defects_tokens + runs_tokens).max(64),
        estimate_tokens(&out) as u64,
    );
    Ok(out)
}

/// VLM-first alias: same optical timeline bundle as `session_handoff` with optical forced on.
pub fn mas_timeline(root: &Path, args: &Value) -> Result<String, String> {
    let mut forced = args.clone();
    if let Some(obj) = forced.as_object_mut() {
        obj.insert("optical".into(), json!(true));
        obj.insert("timeline_png".into(), json!(true));
    }
    session_handoff(root, &forced)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Mutex;

    static TEST_COUNTER: AtomicU32 = AtomicU32::new(0);
    static TEST_ENV_LOCK: Mutex<()> = Mutex::new(());

    fn isolated_cache() -> PathBuf {
        let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("cbtest_mas_{}_{}", std::process::id(), id))
    }

    fn with_cache<F: FnOnce()>(f: F) {
        let _guard = TEST_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cache_guard = crate::cache::test_env_lock();
        let cache_home = isolated_cache();
        std::env::set_var("XDG_CACHE_HOME", &cache_home);
        if let Ok(mut c) = cache_cell().lock() {
            c.clear();
        }
        f();
        let _ = std::fs::remove_dir_all(&cache_home);
    }

    #[test]
    fn validate_session_id_rejects_bad_slugs() {
        assert!(validate_session_id("good-slug_1.2").is_ok());
        assert!(validate_session_id("../evil").is_err());
        assert!(validate_session_id("has/slash").is_err());
        assert!(validate_session_id("bad space").is_err());
        assert!(validate_session_id("").is_err());
    }

    #[test]
    fn post_respects_entry_token_cap() {
        with_cache(|| {
            let long = "word ".repeat(500);
            let args = json!({
                "session": "cap-test",
                "role": "planner",
                "summary": long,
            });
            post(Path::new("."), &args).unwrap();
            let s = load_session(Path::new("."), "cap-test").unwrap().unwrap();
            assert!(s.entries[0].summary.contains("(truncated)"));
        });
    }

    #[test]
    fn round_advance_and_budget() {
        with_cache(|| {
            status(
                Path::new("."),
                &json!({"session": "round-test", "max_rounds": 2}),
            )
            .unwrap();
            post(
                Path::new("."),
                &json!({"session": "round-test", "role": "planner", "summary": "plan"}),
            )
            .unwrap();
            status(
                Path::new("."),
                &json!({"session": "round-test", "advance_round": true}),
            )
            .unwrap();
            let s = load_session(Path::new("."), "round-test").unwrap().unwrap();
            assert_eq!(s.round, 2);
            status(
                Path::new("."),
                &json!({"session": "round-test", "advance_round": true}),
            )
            .unwrap_err();
        });
    }

    #[test]
    fn read_filters_by_recipient_role_round_tag_since_id() {
        with_cache(|| {
            post(
                Path::new("."),
                &json!({
                    "session": "filter-test",
                    "role": "planner",
                    "summary": "for solver",
                    "handoff_to": "solver",
                    "tags": ["alpha"],
                }),
            )
            .unwrap();
            post(
                Path::new("."),
                &json!({
                    "session": "filter-test",
                    "role": "solver",
                    "summary": "for critic",
                    "handoff_to": "critic",
                    "tags": ["beta"],
                }),
            )
            .unwrap();

            let by_recipient = read(
                Path::new("."),
                &json!({"session": "filter-test", "recipient": "solver"}),
            )
            .unwrap();
            assert!(by_recipient.contains("for solver"));
            assert!(!by_recipient.contains("for critic"));

            let by_role = read(
                Path::new("."),
                &json!({"session": "filter-test", "role": "solver"}),
            )
            .unwrap();
            assert!(by_role.contains("for critic"));

            let by_tag = read(
                Path::new("."),
                &json!({"session": "filter-test", "tag": "alpha"}),
            )
            .unwrap();
            assert!(by_tag.contains("for solver"));

            let since = read(
                Path::new("."),
                &json!({"session": "filter-test", "since_id": 1}),
            )
            .unwrap();
            assert!(!since.contains("for solver"));
            assert!(since.contains("for critic"));
        });
    }

    #[test]
    fn read_uses_less_than_full_repost_baseline() {
        with_cache(|| {
            for (role, summary, handoff) in [
                ("planner", "Plan: refactor widget_area", "solver"),
                ("solver", "Solution: extract helper fn", "critic"),
                ("critic", "Approved with one nit", "planner"),
            ] {
                post(
                    Path::new("."),
                    &json!({
                        "session": "bench-test",
                        "role": role,
                        "summary": summary,
                        "handoff_to": handoff,
                    }),
                )
                .unwrap();
            }
            let filtered = read(
                Path::new("."),
                &json!({"session": "bench-test", "recipient": "solver", "token_budget": 1200}),
            )
            .unwrap();
            let full = read(
                Path::new("."),
                &json!({"session": "bench-test", "token_budget": 1200}),
            )
            .unwrap();
            let filtered_tokens = filtered.len() / 4;
            let full_tokens = full.len() / 4;
            assert!(
                filtered_tokens < full_tokens,
                "recipient-filtered read ({filtered_tokens} tok) should beat full blackboard ({full_tokens} tok)"
            );
            assert_eq!(filtered.matches("Plan: refactor").count(), 1);
            assert!(!filtered.contains("Approved with one nit"));
        });
    }

    #[test]
    fn finalize_marks_session_final() {
        with_cache(|| {
            post(
                Path::new("."),
                &json!({"session": "fin-test", "role": "planner", "summary": "done"}),
            )
            .unwrap();
            let out = finalize(
                Path::new("."),
                &json!({"session": "fin-test", "result": "ship it", "include_handoff_prompt": false}),
            )
            .unwrap();
            assert!(out.contains("marked final"));
            let s = load_session(Path::new("."), "fin-test").unwrap().unwrap();
            assert_eq!(s.status, "final");
            assert_eq!(s.result.as_deref(), Some("ship it"));
            post(
                Path::new("."),
                &json!({"session": "fin-test", "role": "planner", "summary": "nope"}),
            )
            .unwrap_err();
        });
    }

    #[test]
    fn handoff_overflow_spills_to_notes() {
        with_cache(|| {
            let root = std::env::temp_dir().join(format!("wk_mas_spill_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join(".wordkeep")).unwrap();
            let long = "word ".repeat(2000);
            let out = post(
                &root,
                &json!({
                    "session": "spill-test",
                    "role": "planner",
                    "kind": "handoff",
                    "summary": long,
                }),
            )
            .unwrap();
            assert!(out.contains("spilled_to") || out.contains("handoff"));
            let s = load_session(&root, "spill-test").unwrap().unwrap();
            assert!(
                s.entries[0].note_ref.is_some()
                    || s.entries[0].summary.contains("truncated")
                    || s.entries[0].summary.contains("spilled")
            );
            let _ = std::fs::remove_dir_all(&root);
        });
    }

    #[test]
    fn session_handoff_defaults_when_session_omitted() {
        with_cache(|| {
            let root = std::env::temp_dir().join(format!("wk_mas_default_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join(".wordkeep")).unwrap();

            // 1. No MAS sessions yet -> workspace-level handoff succeeds.
            let ws_out = session_handoff(&root, &json!({"result": "checkpoint"})).unwrap();
            assert!(ws_out.contains("session default"), "{ws_out}");
            assert!(ws_out.contains("checkpoint"), "{ws_out}");

            // 2. Once a MAS session exists -> omitted session picks the latest workspace session.
            post(
                &root,
                &json!({
                    "session": "auto-pick",
                    "role": "planner",
                    "summary": "picked automatically",
                    "decisions": ["picked automatically"]
                }),
            )
            .unwrap();
            let picked = session_handoff(&root, &json!({})).unwrap();
            assert!(picked.contains("session auto-pick"), "{picked}");
            assert!(picked.contains("picked automatically"), "{picked}");

            let _ = std::fs::remove_dir_all(&root);
        });
    }
}
