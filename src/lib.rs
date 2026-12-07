//! Library test surface for Wordkeep's MCP modules.
//!
//! The production entry point remains the lean `wordkeep` stdio binary. Keeping
//! the modules available as a library target lets `cargo test --lib` exercise
//! their unit tests without changing the binary's runtime structure.

#![allow(dead_code)]

mod artifacts;
mod big_functions;
mod cache;
pub mod call_graph;
mod call_path;
mod coeffects;
mod commit_scope;
mod config;
mod continuation;
mod copper_health;
#[cfg(feature = "dashboard")]
mod dashboard;
mod dead_code;
mod decree;
mod defects;
mod digest;
pub mod diff_map;
mod doc_comment;
mod effect_journal;
pub mod embed;
mod include_graph;
mod incremental;
mod index_stale;
mod integration_hooks;
mod izakaya;
pub mod knowledge;
mod lang;
mod mas;
mod mcp;
mod module_map;
pub mod optical;
mod outline;
mod qwen3_rerank;
mod profile_upsert;
mod progress;
pub mod repo_map;
mod runs;
mod runtime;
pub mod scip;
mod semif;
mod semif_cascade;
mod semif_debias;
#[cfg(feature = "ereshkigal")]
mod semif_gguf;
mod semif_telemetry;
mod semif_visual;
mod session_pressure;
mod shrift;
pub mod stats;
pub mod store;
mod tacet;
mod task_lan;

/// Example / smoke helper: `task_submit` against a real workspace root.
pub fn task_lan_submit_for_test(
    root: &std::path::Path,
    job: &str,
    wait: bool,
) -> Result<String, String> {
    let args = serde_json::json!({ "job": job, "wait": wait });
    task_lan::submit(root, &args)
}
pub mod symbol_context;
mod symbol_def;
mod symbol_diff;
mod symbol_refs;
pub mod symbol_resolve;
mod test_map;
mod trace;
mod trace_profile;
pub mod triage;
mod type_layout;
mod undocumented;
mod usage_examples;
mod walk;
mod workspace;
