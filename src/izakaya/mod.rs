//! Izakaya: local agent presence plus an offline Dream-RSI-style replay lab.
//!
//! Presence is authoritative. Replay advice is read-only and cannot check agents
//! out, move Git refs, or turn advisory claims into locks.

mod model;
mod policy;
pub(crate) mod presence;
mod profiles;
mod replay;
mod store;

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

use crate::mcp;

const HELP: &str = "\
wordkeep izakaya status [--agent ID] [--state checked_in|live_code|suspended|checked_out|stale] [--format json]
wordkeep izakaya check-in --agent ID [--task TEXT] [--claim PATH] [--force] [--no-git]
wordkeep izakaya update --agent ID --lease LEASE [--state live_code|suspended|checked_in] [--checkpoint REF]
wordkeep izakaya check-out --agent ID --lease LEASE [--reason completed|handed_off|abandoned] [--summary TEXT] [--handoff-to ID]
wordkeep izakaya compact
wordkeep izakaya prune [--stale] [--all-orphans]
wordkeep izakaya policy list
wordkeep izakaya policy evaluate --spec FILE [--profile ID]
wordkeep izakaya policy promote --spec FILE [--profile ID]
wordkeep izakaya policy retire --id POLICY
";

pub fn cli(root: &Path, argv: &[String]) -> Result<String, String> {
    if argv.is_empty() || argv[0] == "--help" || argv[0] == "help" {
        return Ok(HELP.to_string());
    }
    match argv[0].as_str() {
        "check-in" => crate::tacet::gate_write(root, "izakaya_check_in")?,
        "update" | "compact" | "prune" => crate::tacet::gate_write(root, "izakaya_update")?,
        "check-out" => crate::tacet::gate_write(root, "izakaya_check_out")?,
        _ => {}
    }
    match argv[0].as_str() {
        "status" | "check-in" | "update" | "check-out" => {
            let mut args = parse_flags(&argv[1..])?;
            if argv[0] == "check-out"
                && (args.get("handoff_to").is_some() || args.get("to").is_some())
            {
                args["handoff"] = json!({
                    "to": args.get("handoff_to").cloned().unwrap_or(json!("")),
                    "summary": args.get("summary").cloned().unwrap_or(json!("")),
                    "mas_session": args.get("mas_session").cloned(),
                    "checkpoint": args.get("checkpoint").cloned(),
                });
                args["reason"] = json!("handed_off");
            }
            let format = args
                .get("format")
                .and_then(Value::as_str)
                .map(str::to_string);
            let value = match argv[0].as_str() {
                "status" => presence::status(root, &args)?,
                "check-in" => presence::check_in(root, &args)?,
                "update" => presence::update(root, &args)?,
                _ => presence::check_out(root, &args)?,
            };
            render(value, format.as_deref())
        }
        "compact" => store::compact_now(root),
        "prune" => {
            let args = parse_flags(&argv[1..])?;
            store::prune_now(
                root,
                args.get("stale").and_then(Value::as_bool).unwrap_or(false),
                args.get("all_orphans")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            )
        }
        "policy" => policy_cli(root, &argv[1..]),
        other => Err(format!("unknown izakaya command {other}\n{HELP}")),
    }
}

fn policy_cli(root: &Path, argv: &[String]) -> Result<String, String> {
    if argv.is_empty() {
        return Err(HELP.into());
    }
    match argv[0].as_str() {
        "list" => render(policy::list(root)?, None),
        "evaluate" | "promote" => {
            let args = parse_flags(&argv[1..])?;
            let format = args
                .get("format")
                .and_then(Value::as_str)
                .map(str::to_string);
            let spec_path = args
                .get("spec")
                .and_then(Value::as_str)
                .ok_or("policy evaluate/promote requires --spec FILE")?;
            let spec = read_spec(root, spec_path)?;
            let profile = args
                .get("profile")
                .and_then(Value::as_str)
                .unwrap_or("coordination");
            let value = if argv[0] == "evaluate" {
                policy::evaluate(root, &spec, profile)?
            } else {
                policy::promote(root, &spec, profile)?
            };
            render(value, format.as_deref())
        }
        "retire" => {
            let args = parse_flags(&argv[1..])?;
            let format = args
                .get("format")
                .and_then(Value::as_str)
                .map(str::to_string);
            let id = args
                .get("id")
                .and_then(Value::as_str)
                .ok_or("policy retire requires --id")?;
            render(policy::retire(root, id)?, format.as_deref())
        }
        other => Err(format!("unknown policy command {other}")),
    }
}

pub fn mcp_tools(root: PathBuf) -> Vec<mcp::Tool> {
    vec![
        tool(&root, "izakaya_status", "Read-only Izakaya board: active agents, stale leases, advisory overlaps, handoffs, and messages. Does not create state. Filter with agent, state, path, since_seq. format text|json.", json!({"type":"object","properties":{
            "agent":{"type":"string"},
            "state":{"type":"string","description":"checked_in|live_code|suspended|checked_out|stale"},
            "path":{"type":"string"},
            "since_seq":{"type":"integer"},
            "include_checked_out":{"type":"boolean"},
            "verbose":{"type":"boolean","description":"Include stale ids, handoff summaries, unread message bodies, and stale advisory lines. Default is active leases only."},
            "format":{"type":"string","enum":["text","json"]},
            "if_none_match":{"type":"string","description":"Optional ETag from a prior izakaya_status call; returns 1-line unchanged (etag=...) when journal/board hash matches."},
            "token_budget":{"type":"integer"}
        }})),
        tool(&root, "izakaya_check_in", "Check in before the first live edit, or resume with lease_id. Returns a lease. Claims are advisory. Optional handoff_id accepts an offered handoff. Does not finalize MAS sessions.", json!({"type":"object","properties":{
            "agent_id":{"type":"string"},
            "role":{"type":"string"},
            "task":{"type":"string"},
            "summary":{"type":"string"},
            "claims":{"type":"array","items":{"type":"object","properties":{"path":{"type":"string"},"symbols":{"type":"array","items":{"type":"string"}},"intent":{"type":"string"}},"additionalProperties":true}},
            "mas_session":{"type":"string"},
            "handoff_id":{"type":"string"},
            "lease_id":{"type":"string"},
            "force":{"type":"boolean"},
            "ttl_secs":{"type":"integer"},
            "idempotency_key":{"type":"string"},
            "expected_revision":{"type":"integer"},
            "observe_git":{"type":"boolean"},
            "format":{"type":"string"},
            "token_budget":{"type":"integer"}
        },"required":["agent_id"]})),
        tool(&root, "izakaya_update", "Heartbeat or move among checked_in, live_code, suspended, and done (checked_out). Suspend of dirty work requires checkpoint. Optional note is a directed message. Auto-resolves lease_id when agent_id has a single active lease.", json!({"type":"object","properties":{
            "agent_id":{"type":"string"},
            "lease_id":{"type":"string","description":"Optional when agent_id has a single active lease."},
            "state":{"type":"string","description":"checked_in|live_code|suspended|done"},
            "summary":{"type":"string"},
            "claims":{"type":"array","items":{"type":"object","properties":{"path":{"type":"string"},"symbols":{"type":"array","items":{"type":"string"}},"intent":{"type":"string"}},"additionalProperties":true}},
            "checkpoint":{"type":"string"},
            "dirty_paths":{"type":"array","items":{"type":"string"}},
            "note":{"type":"object","additionalProperties":true},
            "ack_seqs":{"type":"array","items":{"type":"integer"}},
            "idempotency_key":{"type":"string"},
            "expected_revision":{"type":"integer"},
            "observe_git":{"type":"boolean"},
            "format":{"type":"string"},
            "token_budget":{"type":"integer"}
        },"required":["agent_id"]})),
        tool(&root, "izakaya_check_out", "Release claims and close this incarnation. reason completed|done|handed_off|abandoned. Only handed_off creates an offered handoff capsule (requires summary/mas_session/note_ref). completed/abandoned may pass summary without offering. Izakaya does not call mas_finalize. Auto-resolves lease_id when agent_id has an active lease. Idempotent if already checked out.", json!({"type":"object","properties":{
            "agent_id":{"type":"string"},
            "lease_id":{"type":"string","description":"Optional when agent_id has an active lease."},
            "reason":{"type":"string"},
            "summary":{"type":"string","description":"Optional closeout summary. For completed/abandoned this does not create a handoff offer."},
            "handoff":{"type":"object","description":"Only used when reason is handed_off. Creates an offered handoff capsule.","additionalProperties":true},
            "idempotency_key":{"type":"string"},
            "expected_revision":{"type":"integer"},
            "format":{"type":"string"},
            "token_budget":{"type":"integer"}
        },"required":["agent_id"]})),
        tool(&root, "izakaya_advise", "Apply the promoted advisory policy to current presence and return recommendations. Read-only: cannot assign, suspend, check out, or run git.", json!({"type":"object","properties":{
            "format":{"type":"string"},
            "token_budget":{"type":"integer"}
        }})),
    ]
}

fn tool(root: &Path, name: &'static str, description: &'static str, schema: Value) -> mcp::Tool {
    let root = root.to_path_buf();
    mcp::Tool {
        name,
        description,
        input_schema: schema,
        handler: Box::new(move |args| dispatch(name, &root, args)),
    }
}

fn dispatch(name: &str, root: &Path, args: &Value) -> Result<String, String> {
    let value = match name {
        "izakaya_status" => presence::status(root, args)?,
        "izakaya_check_in" => presence::check_in(root, args)?,
        "izakaya_update" => presence::update(root, args)?,
        "izakaya_check_out" => presence::check_out(root, args)?,
        "izakaya_advise" => policy::advise(root, args)?,
        other => return Err(format!("unknown izakaya tool {other}")),
    };
    if name == "izakaya_status" {
        let mut sc = value.clone();
        if let Some(obj) = sc.as_object_mut() {
            obj.remove("text");
        }
        crate::mcp::set_structured_content(sc);
    }
    let format = args.get("format").and_then(Value::as_str).unwrap_or("text");
    let mut text = if format == "json" {
        serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".into())
    } else {
        value
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    let budget = args
        .get("token_budget")
        .and_then(Value::as_u64)
        .unwrap_or(1200) as usize;
    let max_chars = budget.saturating_mul(4).max(32);
    if text.len() > max_chars {
        let mut end = max_chars;
        while end > 0 && !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
        text.push_str("\n…(truncated)\n");
    }
    // Distilled baseline = on-disk journal + projection (what an agent would re-read),
    // not a fixed 64 — that falsely flagged every presence call as net-negative.
    let baseline = store::distill_baseline_tokens(root).max(64);
    crate::stats::record(name, baseline, (text.len() / 4) as u64);
    Ok(text)
}

fn render(value: Value, format: Option<&str>) -> Result<String, String> {
    if format == Some("json") {
        return serde_json::to_string_pretty(&value).map_err(|e| e.to_string());
    }
    value
        .get("text")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| "missing text".into())
}

fn read_spec(root: &Path, spec: &str) -> Result<Value, String> {
    let path = PathBuf::from(spec);
    let full = if path.is_absolute() {
        path
    } else {
        root.join(path)
    };
    let raw =
        std::fs::read_to_string(&full).map_err(|e| format!("read {}: {e}", full.display()))?;
    serde_json::from_str(&raw).map_err(|e| format!("parse {}: {e}", full.display()))
}

fn parse_flags(argv: &[String]) -> Result<Value, String> {
    let mut obj = serde_json::Map::new();
    let mut claims = Vec::new();
    let mut i = 0;
    while i < argv.len() {
        let flag = argv[i].as_str();
        let take = |i: &mut usize| -> Result<String, String> {
            *i += 1;
            argv.get(*i)
                .cloned()
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match flag {
            "--agent" => {
                obj.insert("agent_id".into(), json!(take(&mut i)?));
            }
            "--lease" => {
                obj.insert("lease_id".into(), json!(take(&mut i)?));
            }
            "--task" => {
                obj.insert("task".into(), json!(take(&mut i)?));
            }
            "--role" => {
                obj.insert("role".into(), json!(take(&mut i)?));
            }
            "--summary" => {
                obj.insert("summary".into(), json!(take(&mut i)?));
            }
            "--state" => {
                obj.insert("state".into(), json!(take(&mut i)?));
            }
            "--reason" => {
                obj.insert("reason".into(), json!(take(&mut i)?));
            }
            "--handoff-to" => {
                obj.insert("handoff_to".into(), json!(take(&mut i)?));
            }
            "--mas-session" => {
                obj.insert("mas_session".into(), json!(take(&mut i)?));
            }
            "--checkpoint" => {
                obj.insert("checkpoint".into(), json!(take(&mut i)?));
            }
            "--format" => {
                obj.insert("format".into(), json!(take(&mut i)?));
            }
            "--if-none-match" => {
                obj.insert("if_none_match".into(), json!(take(&mut i)?));
            }
            "--spec" => {
                obj.insert("spec".into(), json!(take(&mut i)?));
            }
            "--profile" => {
                obj.insert("profile".into(), json!(take(&mut i)?));
            }
            "--id" => {
                obj.insert("id".into(), json!(take(&mut i)?));
            }
            "--path" => {
                obj.insert("path".into(), json!(take(&mut i)?));
            }
            "--idempotency" => {
                obj.insert("idempotency_key".into(), json!(take(&mut i)?));
            }
            "--claim" => claims.push(json!(take(&mut i)?)),
            "--force" => {
                obj.insert("force".into(), json!(true));
            }
            "--no-git" => {
                obj.insert("observe_git".into(), json!(false));
            }
            "--include-checked-out" => {
                obj.insert("include_checked_out".into(), json!(true));
            }
            "--stale" => {
                obj.insert("stale".into(), json!(true));
            }
            "--all-orphans" => {
                obj.insert("all_orphans".into(), json!(true));
            }
            other => return Err(format!("unknown flag {other}")),
        }
        i += 1;
    }
    if !claims.is_empty() {
        obj.insert("claims".into(), Value::Array(claims));
    }
    Ok(Value::Object(obj))
}
