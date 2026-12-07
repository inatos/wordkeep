//! wordkeep - an AI-agnostic MCP server that hands coding agents
//! token-budgeted, high-signal context instead of full-file dumps.
//!
//! Transport: MCP stdio (newline-delimited JSON-RPC 2.0). No async runtime,
//! no network, single static binary - fast cold start when a client spawns it.
//!
//! Tools:
//!   * repo_map         - structural map of the source tree (types, namespaces, signatures)
//!   * outline          - single-file table of contents with line numbers
//!   * symbol_refs      - find where a symbol is defined, called, and referenced
//!   * symbol_resolve   - normalize + locate a symbol with fuzzy / profile hints
//!   * call_graph       - one hop of callers/callees for a function, to scope a refactor
//!   * call_path        - the shortest call chain between two functions (depth-bounded BFS)
//!   * doc_comment      - a symbol's leading doc comment + signature, no body
//!   * symbol_context   - a symbol's body + one call-graph hop + its type_layout, composed
//!   * usage_examples   - a symbol's top call sites with surrounding context lines
//!   * undocumented     - exported symbols lacking a doc comment, ranked by fan-in
//!   * dead_code        - defined symbols with zero callers and zero references
//!   * big_functions    - largest function bodies by line span, ranked
//!   * symbol_diff      - how one symbol's definition changed vs a git ref
//!   * module_map       - symbols grouped by module + cross-module call edges
//!   * diff_map         - functions a git diff changed and their immediate callers
//!   * include_graph    - one hop of #include includers/includees for a header
//!   * type_layout      - fields of a struct/class, flagging non-POD members
//!   * test_map         - which tests reference a symbol, to pick the narrowest run
//!   * batch_context    - condensed symbol_context for many symbols under one budget
//!   * perf_triage      - Tracy hitch profile + hotspot context/tests bundle
//!   * test_impact      - rank tests by how many git-changed symbols they hit
//!   * knowledge_search - BM25 retrieval over docs/, designs, and .cursor rules
//!   * knowledge_answer - extractive synthesis + citations from the same BM25 pipeline
//!   * knowledge_upsert - write/update a markdown section for knowledge_search
//!   * semantic_decide  - SemIf-style typed option probabilities (heuristic v1)
//!   * decree           - Ereshkigal library check/lint/run/test/decide/stats
//!   * trace_summary    - condense a Tracy CSV export into the hottest zones (or diff two)
//!   * trace_profile    - hitch workflow: max-sorted zones + diff_map + index_stale
//!   * runtime_snapshot - summarize the latest Runtime Health census or a capture
//!   * memory_diff      - compare two Runtime Health captures
//!   * locality_hotspots - sampled PMC/ETW/perf address hotspots (when available)
//!   * integration_hooks - curated cross-subsystem call sites + optional call_path
//!   * index_stale      - detect when on-disk indexes lag git changes
//!   * index_health     - path_profiles coverage gaps + proactive stale check
//!   * stats            - how many tokens wordkeep has saved vs reading raw material
//!   * mas_post         - append compact state to a recursive-MAS session blackboard
//!   * mas_read         - read token-budgeted blackboard entries for subagent handoff
//!   * mas_status       - recursion round bookkeeping and convergence hint
//!   * mas_finalize     - finalize a session and optionally promote to knowledge notes
//!   * session_handoff  - paste-ready next-session prime from MAS/defects/runs
//!   * mas_timeline     - opt-in MAS timeline PNG + OCR skim (exact spill SoT)
//!   * defect_upsert    - structured defect registry write
//!   * defect_list      - list unresolved defects (eyeball_fail first)
//!   * shrift_list      - list /shrift ideas (status/freshness/tag)
//!   * shrift_show      - one idea + similar + design-link suggestions
//!   * shrift_upsert    - capture or update an idea stub
//!   * shrift_touch     - refresh idea touched timestamp
//!   * shrift_review    - due/stale/dormant queue + handoff stalest
//!   * shrift_status    - set lifecycle status / accepted links
//!   * shrift_bookmark  - toggle local idea bookmark
//!   * run_record       - metadata-only gate/run history write
//!   * run_history      - filter recent runs and missing artifacts
//!   * artifact_index   - metadata index over configured artifact roots
//!   * session_pressure - heuristic context-pressure signal
//!   * commit_scope     - read-only git dirty-path grouping
//!   * task_submit      - Palaestra LAN job via run_job.sh + Izakaya GPU lease
//!   * task_status      - LAN task status + log tail
//!   * task_fetch       - list pulled artifacts under .cache/palaestra/remote/
//!   * task_cancel      - best-effort kill + release GPU lease
//!   * copper_status    - Copper peer health glance (not job SoT)
//!   * tacet            - workspace silence latch (hard-block durable write tools)
//!
//! Languages: C/C++, GLSL, Rust, Python, C#, and TypeScript via tree-sitter (GLSL
//! through tree-sitter-glsl, a tree-sitter-c fork sharing the C node kinds;
//! TSX and Svelte ride the TypeScript grammar - Svelte by parsing only its
//! `<script>` blocks); Daslang (.das) via a lightweight line scanner, or the
//! vendored grammar when built with `--features daslang`. symbol_refs/call_graph
//! cover the tree-sitter languages; Daslang is mapped by repo_map. doc_comment,
//! symbol_context, and diff_map compose those extractors and parse through the
//! `incremental` tree cache so re-touching a file in a session stays warm.
//! Cross-cutting helpers: `lang` (extension → grammar dispatch), `cache` (on-disk
//! mtime caches so a cold spawn reuses prior work), `incremental` (warm
//! tree-sitter trees within a session), `symbol_def` (shared definition locator),
//! `walk` (skips build/vendor/target and .gitignore'd dirs), `stats` (savings).

mod artifacts;
mod big_functions;
mod cache;
mod call_graph;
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
mod diff_map;
mod doc_comment;
mod effect_journal;
mod embed;
mod include_graph;
mod incremental;
mod index_stale;
mod integration_hooks;
mod izakaya;
mod knowledge;
mod lang;
mod mas;
mod mcp;
mod module_map;
mod optical;
mod outline;
mod qwen3_rerank;
mod profile_upsert;
mod progress;
mod repo_map;
mod runs;
mod runtime;
mod scip;
mod semif;
mod semif_cascade;
mod semif_debias;
#[cfg(feature = "ereshkigal")]
mod semif_gguf;
mod semif_telemetry;
mod semif_visual;
mod session_pressure;
mod shrift;
mod stats;
mod store;
mod tacet;
mod task_lan;
mod symbol_context;
mod symbol_def;
mod symbol_diff;
mod symbol_refs;
mod symbol_resolve;
mod test_map;
mod trace;
mod trace_profile;
mod triage;
mod type_layout;
mod undocumented;
mod usage_examples;
mod walk;
mod workspace;

use serde_json::json;
use std::path::PathBuf;
use std::time::Instant;

/// Wrap a tool handler to record wall-clock latency and outcome via [`stats::finish`].
fn instrument(name: &'static str, inner: mcp::Handler) -> mcp::Handler {
    Box::new(move |args| {
        let t0 = Instant::now();
        let r = inner(args);
        stats::finish(name, t0.elapsed().as_micros() as u64, &r);
        r
    })
}

fn main() {
    // Root resolution order: --root flag > WORDKEEP_ROOT env > cwd.
    let mut root = std::env::var("WORDKEEP_ROOT")
        .map(PathBuf::from)
        .ok()
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));

    let mut want_dashboard = false;
    let mut run_record_args: Option<Vec<String>> = None;
    let mut tacet_args: Option<Vec<String>> = None;
    let mut digest_args: Option<Vec<String>> = None;
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--root" => {
                if let Some(p) = it.next() {
                    root = PathBuf::from(p);
                }
            }
            "dashboard" => want_dashboard = true,
            "run-record" => {
                run_record_args = Some(it.collect());
                break;
            }
            "tacet" => {
                tacet_args = Some(it.collect());
                break;
            }
            "digest" => {
                digest_args = Some(it.collect());
                break;
            }
            "izakaya" => {
                let argv: Vec<String> = it.collect();
                match izakaya::cli(&root, &argv) {
                    Ok(msg) => {
                        if !msg.is_empty() {
                            println!("{msg}");
                        }
                        return;
                    }
                    Err(e) => {
                        eprintln!("[wordkeep] izakaya: {e}");
                        std::process::exit(1);
                    }
                }
            }
            "--help" | "-h" => {
                eprintln!(
                    "wordkeep [--root <workspace>]   speak MCP over stdio (default)\n\
                     wordkeep run-record [flags]     record gate/run metadata (no command exec)\n\
                     wordkeep tacet on|off|status    workspace silence latch for durable writes\n\
                     wordkeep digest -- <cmd...>    compress noisy git/test output (fail-open)\n\
                     wordkeep izakaya <command>      agent presence / replay (see izakaya --help)\n\
                     wordkeep dashboard              live savings dashboard (build --features dashboard)"
                );
                return;
            }
            _ => {}
        }
    }

    if let Some(argv) = digest_args {
        let code = digest::cli(&argv);
        std::process::exit(code);
    }

    if let Some(argv) = tacet_args {
        match tacet::cli(&root, &argv) {
            Ok(msg) => {
                println!("{msg}");
                return;
            }
            Err(e) => {
                eprintln!("[wordkeep] tacet: {e}");
                std::process::exit(1);
            }
        }
    }

    if let Some(argv) = run_record_args {
        if let Err(e) = tacet::gate_write(&root, "run_record") {
            eprintln!("run-record error: {e}");
            std::process::exit(1);
        }
        match runs::cli_record(&root, &argv) {
            Ok(()) => return,
            Err(code) => std::process::exit(code),
        }
    }

    if want_dashboard {
        #[cfg(feature = "dashboard")]
        {
            if let Err(e) = dashboard::run() {
                eprintln!("[wordkeep] dashboard error: {e}");
                std::process::exit(1);
            }
            return;
        }
        #[cfg(not(feature = "dashboard"))]
        {
            eprintln!(
                "[wordkeep] the `dashboard` subcommand requires building with `--features dashboard`."
            );
            std::process::exit(2);
        }
    }

    eprintln!("[wordkeep] root = {}", root.display());
    stats::set_workspace_root(&root);

    let root_map = root.clone();
    let root_outline = root.clone();
    let root_refs = root.clone();
    let root_resolve = root.clone();
    let root_cg = root.clone();
    let root_callpath = root.clone();
    let root_doc = root.clone();
    let root_ctx = root.clone();
    let root_usage = root.clone();
    let root_undoc = root.clone();
    let root_dead = root.clone();
    let root_big = root.clone();
    let root_symdiff = root.clone();
    let root_modmap = root.clone();
    let root_diff = root.clone();
    let root_inc = root.clone();
    let root_layout = root.clone();
    let root_tests = root.clone();
    let root_batch_context = root.clone();
    let root_perf_triage = root.clone();
    let root_test_impact = root.clone();
    let root_kb = root.clone();
    let root_kb_answer = root.clone();
    let root_kb_upsert = root.clone();
    let root_semif = root.clone();
    let root_decree = root.clone();
    let root_trace = root.clone();
    let root_trace_profile = root.clone();
    let root_runtime_snapshot = root.clone();
    let root_memory_diff = root.clone();
    let root_locality_hotspots = root.clone();
    let root_hooks = root.clone();
    let root_stale = root.clone();
    let root_index_health = root.clone();
    let root_mas_post = root.clone();
    let root_mas_read = root.clone();
    let root_mas_status = root.clone();
    let root_mas_finalize = root.clone();
    let root_session_handoff = root.clone();
    let root_mas_timeline = root.clone();
    let root_defect_upsert = root.clone();
    let root_defect_list = root.clone();
    let root_shrift_list = root.clone();
    let root_shrift_show = root.clone();
    let root_shrift_upsert = root.clone();
    let root_shrift_touch = root.clone();
    let root_shrift_review = root.clone();
    let root_shrift_status = root.clone();
    let root_shrift_bookmark = root.clone();
    let root_run_record = root.clone();
    let root_run_history = root.clone();
    let root_artifact_index = root.clone();
    let root_session_pressure = root.clone();
    let root_commit_scope = root.clone();
    let root_profile_upsert = root.clone();
    let root_tacet = root.clone();
    let root_prefetch = root.clone();
    let root_task_lan = root.clone();
    let root_server = root.clone();
    let root_izakaya = root;

    let mut raw_tools = vec![
        mcp::Tool {
            name: "repo_map",
            description: "Token-budgeted STRUCTURAL map of the source tree (C/C++, GLSL, Rust, \
                          Python, Daslang, and C#). Default mode auto is files-first (paths + symbol \
                          counts); pass expand or mode:\"symbols\" for signatures. On truncate, re-call \
                          with continuation to page. Call this INSTEAD of reading whole files when you \
                          need to locate code or understand layout cheaply.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Subdirs (relative to root) to map. Default: profile / default_paths / src." },
                    "profile": { "type": "string",
                                 "description": "Named path_profiles entry from .wordkeep/config.json (ignored when paths is set)." },
                    "pattern": { "type": "string",
                                 "description": "Case-insensitive substring filter on file path. With mode auto, also selects symbols mode." },
                    "mode": { "type": "string", "enum": ["auto", "files", "symbols"],
                              "description": "auto (default): files-first unless pattern is set; files = paths+counts; symbols = full signatures." },
                    "rank": { "type": "string", "enum": ["alpha", "pagerank"],
                              "description": "File ordering: \"alpha\" (default deterministic walk order) or \"pagerank\" (Personalized PageRank + git recency)." },
                    "expand": { "type": "array", "items": { "type": "string" },
                                "description": "Relative file paths to fully expand with symbols even in files mode." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 8000." },
                    "continuation": continuation::schema_prop()
                }
            }),
            handler: Box::new(move |args| repo_map::build(&root_map, args)),
        },
        mcp::Tool {
            name: "outline",
            description: "Token-budgeted TABLE OF CONTENTS for a SINGLE file (or a small files[] \
                          batch under one budget): top-level namespaces, types, and function \
                          signatures, or Markdown heading TOC + frontmatter summary (.md/.mdc/.markdown), \
                          each with line numbers/ranges in source order. Use it to jump \
                          straight to a definition (read just that line range) instead of reading \
                          the whole file. Covers C/C++, GLSL, Rust, Python, TypeScript/TSX/Svelte, \
                          C#, Daslang, and Markdown. Accepts basename or profile/paths when resolving.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "file": { "type": "string",
                              "description": "Path (relative to root) of the file to outline. Alias: path." },
                    "path": { "type": "string",
                              "description": "Alias for file; same meaning." },
                    "files": { "type": "array", "items": { "type": "string" },
                               "description": "Batch: outline several files under one shared token_budget." },
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Search roots for basename resolution (with profile)." },
                    "profile": { "type": "string",
                                 "description": "Named path_profiles entry for basename resolution." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 2400." },
                    "if_none_match": { "type": "string",
                                       "description": "Optional ETag from a prior outline call; returns 1-line unchanged (etag=...) when source hashes match." },
                    "continuation": continuation::schema_prop()
                }
            }),
            handler: Box::new(move |args| outline::build(&root_outline, args)),
        },
        mcp::Tool {
            name: "symbol_refs",
            description: "Find where a symbol is DEFINED, CALLED, and otherwise referenced \
                          across the tree (C/C++, GLSL, Rust, Python, C#, TypeScript/TSX/Svelte). Uses \
                          tree-sitter to classify each exact-name occurrence, so it ignores comments, \
                          strings, and substring collisions. The first call warms a per-file memo; \
                          later calls for any symbol skip re-parsing. On truncate, re-call with \
                          continuation to page. Use to trace a function/type before changing it.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "symbol": { "type": "string",
                                "description": "Exact symbol name to locate (function, type, method)." },
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Subdirs (relative to root) to search. Default: .wordkeep/config.json default_paths, else src only." },
                    "kind": { "type": "string", "enum": ["all", "def", "call", "ref"],
                              "description": "Restrict to definitions, calls, or plain refs. Default \"all\"." },
                    "max": { "type": "integer", "description": "Max occurrences to list. Default 60." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 1200." },
                    "continuation": continuation::schema_prop()
                },
                "required": ["symbol"]
            }),
            handler: Box::new(move |args| symbol_refs::find(&root_refs, args)),
        },
        mcp::Tool {
            name: "symbol_resolve",
            description: "Normalize a messy symbol name (::Foo, ns::Bar<T>) and locate its \
                          definition; on miss, scan other path_profiles and return ranked \
                          suggestions / did-you-mean. Prefer this when symbol_refs or \
                          symbol_context return not-found, or before guessing a profile.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "symbol": { "type": "string",
                                "description": "Symbol name (qualified, templated, or bare)." },
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Subdirs to search. Default: profile / default_paths / src." },
                    "profile": { "type": "string",
                                 "description": "Named path_profiles entry (ignored when paths is set)." },
                    "max": { "type": "integer",
                             "description": "Max suggestions to list on miss. Default 8." },
                    "semantic": { "type": "boolean",
                                  "description": "Allow potion-code-16M-v2 semantic fallback alongside FTS5 when exact and fuzzy lookup miss (requires --features semantic-m2v or embeddings). Default true." }
                },
                "required": ["symbol"]
            }),
            handler: Box::new(move |args| symbol_resolve::resolve(&root_resolve, args)),
        },
        mcp::Tool {
            name: "call_graph",
            description: "One hop of the call graph for a function (C/C++, GLSL, Rust, Python, \
                          TypeScript/TSX/Svelte): the functions it CALLS (callees) and the functions \
                          that CALL it (callers), each with a file:line site. Built on the same \
                          tree-sitter classifier as symbol_refs, with results cached per file. Use \
                          to scope the blast radius before changing a signature. Names match on their \
                          trailing :: segment, so `Bar`, `Foo::Bar`, and `void Foo::Bar()` all line up.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "symbol": { "type": "string",
                                "description": "Function name to analyze (plain or qualified)." },
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Subdirs (relative to root) to search. Default: .wordkeep/config.json default_paths, else src only." },
                    "direction": { "type": "string", "enum": ["both", "callers", "callees"],
                                   "description": "Which edges to report. Default \"both\"." },
                    "max": { "type": "integer", "description": "Max entries per list. Default 60." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 1200." }
                },
                "required": ["symbol"]
            }),
            handler: Box::new(move |args| call_graph::build(&root_cg, args)),
        },
        mcp::Tool {
            name: "call_path",
            description: "Given two functions, return the shortest CALL CHAIN from one to the \
                          other - a depth-bounded, cycle-safe BFS over the same one-hop edges \
                          call_graph distils - so you can trace how a leaf change propagates up \
                          to an entry point (or down to a primitive) without walking call_graph \
                          by hand. Names match on their trailing :: segment. Token-budgeted.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "from": { "type": "string",
                              "description": "Caller-side function to start from (plain or qualified)." },
                    "to": { "type": "string",
                            "description": "Callee-side function to reach (plain or qualified)." },
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Subdirs (relative to root) to search. Default: .wordkeep/config.json default_paths, else src only." },
                    "max_depth": { "type": "integer",
                                   "description": "Max hops to search. Default 8." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 1200." }
                },
                "required": ["from", "to"]
            }),
            handler: Box::new(move |args| call_path::build(&root_callpath, args)),
        },
        mcp::Tool {
            name: "doc_comment",
            description: "Given a symbol, return JUST its leading documentation (///, /** */, \
                          \"\"\"…\"\"\", JSDoc) plus its signature - its intent and contract without \
                          the body. tree-sitter reads the comment nodes adjacent to the \
                          declaration; the definition is found by the shared symbol locator. \
                          Covers C/C++, GLSL, Rust, Python, TypeScript/TSX/Svelte.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "symbol": { "type": "string",
                                "description": "Symbol whose doc comment to return (function, type, method)." },
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Subdirs (relative to root) to search. Default: .wordkeep/config.json default_paths, else src only." }
                },
                "required": ["symbol"]
            }),
            handler: Box::new(move |args| doc_comment::build(&root_doc, args)),
        },
        mcp::Tool {
            name: "symbol_context",
            description: "Given a symbol, return its definition body PLUS one hop of call_graph \
                          (callees + callers) and, when it is a record, its type_layout - composing \
                          the existing extractors into a single 'everything I need to edit this \
                          safely' payload, still token-budgeted. Covers C/C++, GLSL, Rust, Python, \
                          TypeScript/TSX/Svelte.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "symbol": { "type": "string",
                                "description": "Symbol to assemble context for (function, type, method)." },
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Subdirs (relative to root) to search. Default: .wordkeep/config.json default_paths, else src only." },
                    "max": { "type": "integer", "description": "Max callers/callees to list before a continuation page. Default 8." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 1600." },
                    "if_none_match": { "type": "string",
                                       "description": "Optional ETag from a prior symbol_context call; returns 1-line unchanged (etag=...) when source/graph hashes match." },
                    "continuation": continuation::schema_prop()
                },
                "required": ["symbol"]
            }),
            handler: Box::new(move |args| symbol_context::build(&root_ctx, args)),
        },
        mcp::Tool {
            name: "usage_examples",
            description: "Given a symbol, return its few highest-signal CALL SITES with \
                          surrounding context lines (not just locations), so you see how an API \
                          is actually used in practice. Reuses the symbol_refs call classifier to \
                          find the sites, then reads a few lines around each. Token-budgeted.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "symbol": { "type": "string",
                                "description": "Symbol whose call sites to show." },
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Subdirs (relative to root) to search. Default: .wordkeep/config.json default_paths, else src only." },
                    "max": { "type": "integer", "description": "Max call sites to show. Default 5." },
                    "context": { "type": "integer",
                                 "description": "Context lines above/below each site. Default 2." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 1200." }
                },
                "required": ["symbol"]
            }),
            handler: Box::new(move |args| usage_examples::build(&root_usage, args)),
        },
        mcp::Tool {
            name: "undocumented",
            description: "List exported symbols (functions and records) that LACK a leading doc \
                          comment, ranked by fan-in (how many distinct functions call them), so \
                          you know which public APIs most need documentation. Reuses the \
                          doc_comment locator for doc-presence and call_graph for caller counts. \
                          Skips leading-underscore names unless \"include_private\". Token-budgeted.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Subdirs (relative to root) to scan. Default: .wordkeep/config.json default_paths, else src only." },
                    "include_private": { "type": "boolean",
                                         "description": "Include leading-underscore names. Default false." },
                    "max": { "type": "integer", "description": "Max symbols to list. Default 40." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 1200." }
                }
            }),
            handler: Box::new(move |args| undocumented::build(&root_undoc, args)),
        },
        mcp::Tool {
            name: "dead_code",
            description: "List defined symbols (functions and records) with ZERO callers and \
                          ZERO non-def references across the tree - likely removable exports. \
                          Reuses call_graph fan-in and symbol_refs occurrence tallies. Tags \
                          public/exported/header symbols [public], probable entry points \
                          (main, test files) [entry?], symbols used only under generated_paths \
                          [gen-only], and stale symbols [stale Nd] via git last-touch. Ranks \
                          clean stale dead code first. Token-budgeted.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Subdirs (relative to root) to scan. Default: .wordkeep/config.json default_paths, else src only." },
                    "generated_paths": { "type": "array", "items": { "type": "string" },
                                         "description": "Optional extra dirs (e.g. build, vendor) to scan for \
                                                         references only; symbols used there but not in paths \
                                                         are tagged [gen-only]. Default []." },
                    "stale_days": { "type": "integer",
                                    "description": "Tag and rank symbols in files last touched this many days ago or more. Default 90." },
                    "include_private": { "type": "boolean",
                                         "description": "Include leading-underscore names. Default false." },
                    "max": { "type": "integer", "description": "Max symbols to list. Default 40." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 1200." }
                }
            }),
            handler: Box::new(move |args| dead_code::build(&root_dead, args)),
        },
        mcp::Tool {
            name: "big_functions",
            description: "List the largest function bodies by line span, ranked, as refactor \
                          candidates - find complex code without reading every file. Reuses \
                          symbol_def function spans. Token-budgeted.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Subdirs (relative to root) to scan. Default: .wordkeep/config.json default_paths, else src only." },
                    "max": { "type": "integer", "description": "Max functions to list. Default 30." },
                    "min_lines": { "type": "integer",
                                   "description": "Minimum line span to include. Default 1." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 1200." },
                    "continuation": continuation::schema_prop()
                }
            }),
            handler: Box::new(move |args| big_functions::build(&root_big, args)),
        },
        mcp::Tool {
            name: "symbol_diff",
            description: "Given a symbol and a git ref, show how THAT ONE symbol's definition \
                          changed - stacked old/new body excerpts when the signature is unchanged, \
                          a labeled old/new signature section plus span hunks when both changed \
                          (optional stacked old/new body when body is true), otherwise +/- hunks \
                          within its tree-sitter span. A focused complement to diff_map's tree-wide \
                          list. Token-budgeted.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "symbol": { "type": "string",
                                "description": "Symbol whose definition diff to show." },
                    "ref": { "type": "string",
                             "description": "Git revision to diff against. Default \"HEAD\"." },
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Subdirs to search for the definition. Default: .wordkeep/config.json default_paths, else src only." },
                    "context": { "type": "integer",
                                 "description": "Unified diff context lines. Default 3." },
                    "body": { "type": "boolean",
                              "description": "When signature changed, also append stacked old/new body excerpts. Default false." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 1200." }
                },
                "required": ["symbol"]
            }),
            handler: Box::new(move |args| symbol_diff::build(&root_symdiff, args)),
        },
        mcp::Tool {
            name: "module_map",
            description: "Group symbols by directory/module and report CROSS-MODULE call edges \
                          (coupling) - outgoing (→) and incoming (←) - so you see architectural \
                          dependency shape at a glance. Optional per-edge caller→callee samples, \
                          min_edge count filter, and focus module prefix. Reuses call_graph adjacency. \
                          Token-budgeted.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Subdirs (relative to root) to scan. Default: .wordkeep/config.json default_paths, else src only." },
                    "depth": { "type": "integer",
                               "description": "Truncate module path to this many components (e.g. 2 → src/audio)." },
                    "max": { "type": "integer", "description": "Max modules to list. Default 40." },
                    "samples": { "type": "integer",
                                 "description": "Max caller→callee pairs to show per outgoing edge. Default 3; 0 disables." },
                    "min_edge": { "type": "integer",
                                  "description": "Drop cross-module edges with fewer call pairs than this. Default 1." },
                    "focus": { "type": "string",
                               "description": "Show only modules matching this prefix or coupled to one that does. Default \"\" (all)." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 1200." },
                    "continuation": continuation::schema_prop()
                }
            }),
            handler: Box::new(move |args| module_map::build(&root_modmap, args)),
        },
        mcp::Tool {
            name: "include_graph",
            description: "One hop of the C/C++ `#include` graph for a header: what it INCLUDES \
                          (includees) and which files INCLUDE it (includers). A fast line scanner \
                          (no preprocessor) - use it to scope the blast radius of an ABI/header \
                          change before editing a .h. Match is by basename, refined by path suffix \
                          when the query contains a '/'.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "header": { "type": "string",
                                "description": "Header to analyze: a basename (\"scripting.h\") or path suffix (\"scripting/scripting.h\")." },
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Subdirs (relative to root) to search. Default: .wordkeep/config.json default_paths, else src only." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 1200." }
                },
                "required": ["header"]
            }),
            handler: Box::new(move |args| include_graph::build(&root_inc, args)),
        },
        mcp::Tool {
            name: "type_layout",
            description: "Dump the FIELDS of a struct/class/union (C/C++ or Rust) in declaration \
                          order - each field's type and name - and flag members that look non-POD \
                          (std::string/vector/map, smart pointers, std::function, virtuals, Rust \
                          String/Vec/Box/Rc). Accepts type, symbol, or name. Use it to check \
                          struct/class fields stay POD-friendly or to understand a type's memory \
                          shape before changing it.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "type": { "type": "string",
                              "description": "Type name to lay out (struct/class/union). Aliases: symbol, name." },
                    "symbol": { "type": "string",
                                "description": "Alias for type." },
                    "name": { "type": "string",
                              "description": "Alias for type." },
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Subdirs (relative to root) to search. Default: .wordkeep/config.json default_paths, else src only." },
                    "profile": { "type": "string",
                                 "description": "Named path_profiles entry (ignored when paths is set)." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 1200." }
                }
            }),
            handler: Box::new(move |args| type_layout::build(&root_layout, args)),
        },
        mcp::Tool {
            name: "diff_map",
            description: "Given a git ref (default HEAD) or the working tree, list the functions \
                          whose definitions the diff CHANGED and, via one hop of call_graph, their \
                          immediate CALLERS - the blast radius of a change without reading every \
                          hunk. Parses the unified diff for changed lines, then maps them back to \
                          enclosing function spans. Returns a graceful note when git is unavailable \
                          or the path is not a repo.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "ref": { "type": "string",
                             "description": "Git revision to diff against (e.g. HEAD, main, a SHA). Default \"HEAD\"." },
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Subdirs (relative to root) to scope the diff and caller search. Default: .wordkeep/config.json default_paths, else src only." },
                    "max": { "type": "integer",
                             "description": "Max distinct changed symbols to resolve callers for. Default 40." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 1200." }
                }
            }),
            handler: Box::new(move |args| diff_map::build(&root_diff, args)),
        },
        mcp::Tool {
            name: "test_map",
            description: "Given a symbol (or name alias), list the TEST files that reference it (definitions, \
                          calls, refs), ranked by hit count, so you can run the narrowest relevant \
                          suite instead of everything. Reuses the symbol_refs tree-sitter classifier, \
                          scoped to the test tree (default [\"tests\"]). Optional \"tags\" filters to \
                          Catch2 tag(s) (e.g. [\"unit\"]) and prints a filter command.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "symbol": { "type": "string",
                                "description": "Symbol the tests should reference. Alias: name." },
                    "name": { "type": "string",
                              "description": "Alias for symbol." },
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Test roots (relative to root). Default [\"tests\"]." },
                    "profile": { "type": "string",
                                 "description": "Named path_profiles entry (ignored when paths is set)." },
                    "tags": { "type": "array", "items": { "type": "string" },
                              "description": "Catch2 tag filter - file must contain all listed tags (e.g. [\"unit\"])." },
                    "max": { "type": "integer", "description": "Max test files to list. Default 40." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 1200." }
                }
            }),
            handler: Box::new(move |args| test_map::build(&root_tests, args)),
        },
        mcp::Tool {
            name: "batch_context",
            description: "Condensed symbol_context for many symbols under one shared token budget. \
                          Builds call_graph adjacency once, then emits per-symbol sections \
                          (signature/body + callers/callees). Truncates later symbols when over budget.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "symbols": { "type": "array", "items": { "type": "string" },
                                 "description": "Symbol names to gather context for." },
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Subdirs to search. Default: profile / default_paths / src." },
                    "profile": { "type": "string",
                                 "description": "Named path_profiles entry (ignored when paths is set)." },
                    "include": { "type": "array", "items": { "type": "string" },
                                 "description": "Sections: \"context\" and/or \"refs\" (default both)." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens for the whole batch. Default 4000." }
                },
                "required": ["symbols"]
            }),
            handler: Box::new(move |args| triage::batch_context(&root_batch_context, args)),
        },
        mcp::Tool {
            name: "perf_triage",
            description: "Tracy hitch workflow plus hotspot code/tests: runs trace_profile, extracts \
                          top zone names, then appends condensed symbol_context + test_map for up to \
                          3 hotspots (or pass \"symbol\" to override). Optionally hints memory_diff / \
                          locality_hotspots when a runtime snapshot exists.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "file": { "type": "string",
                              "description": "Trace file (.csv or .tracy). Default: newest in dir." },
                    "baseline": { "type": "string",
                                  "description": "Optional second capture for regression diff." },
                    "dir": { "type": "string", "description": "Trace directory relative to root. Default \"debug\"." },
                    "git_ref": { "type": "string",
                                 "description": "Git ref for diff_map and index_stale. Default \"HEAD\"." },
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Subdirs for symbol lookup / diff_map." },
                    "symbol": { "type": "string",
                                "description": "Override hotspot extraction; use this symbol for context/tests." },
                    "top": { "type": "integer", "description": "Zone rows in trace section. Default 18." },
                    "diff_max": { "type": "integer", "description": "Max changed symbols in diff_map section. Default 25." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens for the whole bundle. Default 4000." }
                }
            }),
            handler: Box::new(move |args| triage::perf_triage(&root_perf_triage, args)),
        },
        mcp::Tool {
            name: "test_impact",
            description: "From a git diff, list changed symbols and rank test files by how many of \
                          those symbols they reference. Prints a suggested ctest filter via \
                          test_command / Catch2 tags.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "ref": { "type": "string",
                             "description": "Git revision to diff against. Default \"HEAD\"." },
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Subdirs to scope the diff. Default: profile / default_paths." },
                    "max": { "type": "integer",
                             "description": "Max changed symbols / test files to list. Default 40." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 2400." }
                }
            }),
            handler: Box::new(move |args| triage::test_impact(&root_test_impact, args)),
        },
        mcp::Tool {
            name: "knowledge_search",
            description: "BM25 retrieval over project markdown (docs/, designs, .cursor rules, README). \
                          Returns the top-k most relevant chunks for a query instead of always-loading \
                          every rule. On truncate, re-call with continuation to page. Use to recall \
                          conventions, pitfalls, and design decisions.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string",
                               "description": "Natural-language or keyword query." },
                    "k": { "type": "integer", "description": "Chunks to return. Default 5." },
                    "roots": { "type": "array", "items": { "type": "string" },
                               "description": "Doc roots to search. Default default_doc_roots or .cursor/rules, docs, .github, README.md." },
                    "include_defects": { "type": "boolean",
                                         "description": "Boost unresolved .wordkeep/defects.json into results. Default true." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 1200." },
                    "semantic": { "type": "boolean",
                                  "description": "Include dense vector leg in 3-way RRF alongside SQLite FTS5 + BM25 (uses potion-retrieval-32M under --features semantic-m2v, or legacy fastembed under --features embeddings). Default true. Without compiled embeddings, explicit semantic:true soft-falls back to SemIf heuristic rerank." },
                    "semif": { "type": "boolean",
                               "description": "Rerank BM25 head with SemIf heuristic scorer (semantic_decide). Default false. Distinct from embedding semantic." },
                    "reranker": { "type": "boolean",
                                  "description": "Opt-in Qwen3-Reranker-0.6B ChatML judge over the top-20 RRF head (also QWEN3_RERANKER=1 / qwen3_reranker.enabled). Falls back to stage-1 RRF when unavailable. Default false — Model2Vec/BM25 stays default." },
                    "optical": { "type": "boolean",
                                 "description": "Opt-in Optical Compression Tier (OCT): render hit pages to PNG + OCR-decode skim (≤10×) with exact fallback. Default false until eval gate." },
                    "optical_max_ratio": { "type": "number",
                                           "description": "Max text/vision ratio for OCT (default 10). Cap 20; code signatures always exact." },
                    "optical_mode": { "type": "string",
                                      "description": "Force vision mode: tiny|small|base|large (DeepSeek-OCR native resolutions)." },
                    "optical_gpu": { "type": "boolean",
                                     "description": "Prefer Copper/Aeron deepseek-ocr job when peer healthy (default true); else glyph-OCR." },
                    "continuation": continuation::schema_prop()
                },
                "required": ["query"]
            }),
            handler: Box::new(move |args| knowledge::search(&root_kb, args)),
        },
        mcp::Tool {
            name: "knowledge_answer",
            description: "Extractive synthesis from BM25 knowledge hits (no LLM): a short answer \
                          built from top snippets plus numbered citations. Same index as \
                          knowledge_search; use when you need a compact answer rather than raw chunks.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string",
                               "description": "Natural-language or keyword query." },
                    "k": { "type": "integer", "description": "Candidate chunks before citation cap. Default max_citations." },
                    "max_citations": { "type": "integer",
                                       "description": "Citations to include. Default 5." },
                    "roots": { "type": "array", "items": { "type": "string" },
                               "description": "Doc roots to search. Default default_doc_roots or .cursor/rules, docs, .github, README.md." },
                    "include_defects": { "type": "boolean",
                                         "description": "Boost unresolved .wordkeep/defects.json into results. Default true." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens for the whole answer+citations output. Default 1200." },
                    "semantic": { "type": "boolean",
                                  "description": "Include dense vector leg in 3-way RRF alongside SQLite FTS5 + BM25 (uses potion-retrieval-32M under --features semantic-m2v, or legacy fastembed under --features embeddings). Default true. Without compiled embeddings, explicit semantic:true soft-falls back to SemIf heuristic rerank." },
                    "semif": { "type": "boolean",
                               "description": "Rerank BM25 head with SemIf heuristic scorer. Default false." }
                },
                "required": ["query"]
            }),
            handler: Box::new(move |args| knowledge::answer(&root_kb_answer, args)),
        },
        mcp::Tool {
            name: "knowledge_upsert",
            description: "Write or update a markdown section under .cursor/rules/, docs/, \
                          .wordkeep/notes/, root README.md, or configured knowledge_write_roots \
                          so the next knowledge_search can retrieve it. Default mode upsert_section \
                          replaces an existing # heading body or appends a new section. mode pitfall \
                          formats symptom/root_cause/fix (+ optional test_tag). Reports all missing \
                          mode-specific fields together.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string",
                              "description": "Relative path (.md/.mdc). README.md or under allowed write roots." },
                    "heading": { "type": "string",
                                 "description": "Section heading (written as # heading). Required except mode pitfall." },
                    "body": { "type": "string",
                              "description": "Markdown body for the section (no leading #). Required except mode pitfall." },
                    "description": { "type": "string",
                                       "description": "Frontmatter description when creating a new .mdc file." },
                    "always_apply": { "type": "boolean",
                                      "description": "Frontmatter alwaysApply when creating a new .mdc file. Default false." },
                    "mode": { "type": "string",
                              "enum": ["upsert_section", "append_section", "replace_file", "pitfall"],
                              "description": "upsert_section (default): replace heading body or append; append_section: always append; replace_file: overwrite whole file; pitfall: structured symptom/root_cause/fix entry." },
                    "symptom": { "type": "string", "description": "Required for mode pitfall - what the user sees." },
                    "root_cause": { "type": "string", "description": "Required for mode pitfall - why it happens." },
                    "fix": { "type": "string", "description": "Required for mode pitfall - verified fix." },
                    "test_tag": { "type": "string", "description": "Optional Catch2 tag for mode pitfall (e.g. unit)." },
                    "effect_session": { "type": "string",
                                        "description": "Optional MAS session slug. When set, the write is journaled for revertible effects; session must exist and be open." }
                },
                "required": ["path"]
            }),
            handler: Box::new(move |args| knowledge::upsert(&root_kb_upsert, args)),
        },
        mcp::Tool {
            name: "semantic_decide",
            description: "SemIf-style semantic decision: unstructured state + runtime question + \
                          typed options → option probabilities (no answer decoding). Optional \
                          visual_evidence (protocol_version:1, png_paths, sha256, clipped) enables \
                          hybrid vision draft with abstain on clipped/hash-mismatch; text scorer \
                          remains SoT. Returns JSON with chosen, probabilities, abstain, \
                          prompt_sha256, timing_us, and fallback.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string",
                            "description": "Decision id (default \"decision\")." },
                    "state": { "description": "Unstructured state: string, JSON object, or array." },
                    "question": { "type": "string",
                                  "description": "Runtime criterion / question." },
                    "options": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "id": { "type": "string" },
                                "description": { "type": "string" }
                            },
                            "required": ["id", "description"]
                        },
                        "description": "Typed options (2–16 typical)."
                    },
                    "top_k": { "type": "integer",
                               "description": "Keep only the top-k options by probability." },
                    "batch": {
                        "type": "array",
                        "description": "Shared-state batch: each row has id/question/options; state is taken from the top-level state field.",
                        "items": { "type": "object" }
                    },
                    "visual_evidence": {
                        "type": "object",
                        "description": "Typed vision evidence (not stringified into state). Requires protocol_version:1.",
                        "properties": {
                            "protocol_version": { "type": "integer", "description": "Must be 1." },
                            "png_paths": { "type": "array", "items": { "type": "string" } },
                            "sha256": { "type": "array", "items": { "type": "string" } },
                            "page_spans": { "type": "array", "items": { "type": "string" } },
                            "provenance": { "type": "string" },
                            "clipped": { "type": "boolean" }
                        }
                    }
                }
            }),
            handler: Box::new(move |args| semif::decide(&root_semif, args)),
        },
        mcp::Tool {
            name: "decree",
            description: "Ereshkigal decision-language library tools. method=check|lint|schema \
                          (in-process parse of .esk/TOML / JSON Schema), or method=run|test|decide|stats \
                          via a resident `ereshkigal serve --stdio` child. Host-agnostic: no game/ECS \
                          wording. Pass lib to override semif.decrees.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "method": {
                        "type": "string",
                        "enum": ["check", "lint", "schema", "run", "test", "decide", "stats", "feedback"],
                        "description": "check/lint/schema/feedback do not need GGUF. run/test/decide/stats use shared scorer or ereshkigal serve."
                    },
                    "lib": { "type": "string",
                             "description": "Decree library directory (default: semif.decrees)." },
                    "decree": { "type": "string", "description": "Decree name for method=decide." },
                    "program": { "type": "string", "description": "Program name for method=run." },
                    "state": { "description": "JSON state for decide/run." },
                    "split": { "type": "string",
                               "description": "Gold split for method=test (dev|test|all)." },
                    "prompt_sha256": { "type": "string", "description": "Prompt digest for method=feedback." },
                    "chosen": { "type": "string", "description": "Chosen option id for method=feedback." },
                    "outcome": { "type": "string", "description": "Outcome label for method=feedback." },
                    "override_id": { "type": "string", "description": "Optional override option id for method=feedback." }
                },
                "required": ["method"]
            }),
            handler: Box::new(move |args| decree::dispatch(&root_decree, args)),
        },
        mcp::Tool {
            name: "trace_summary",
            description: "Condense a Tracy capture into the hottest zones: \
                          total ms, share, call count, mean us, and source site. Use sort_by: \"max\" \
                          when the user reports hitches - mean can hide single-frame spikes. Accepts a \
                          pre-exported .csv (debug/trace_*.csv) or a native .tracy capture (exported \
                          on the fly via tracy-csvexport). Set \"baseline\" to diff two captures and \
                          surface per-zone regressions instead. For the full hitch workflow use trace_profile.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "file": { "type": "string",
                              "description": "Trace to summarize: a .csv export or native .tracy capture (name or path). Default: newest .csv in dir." },
                    "baseline": { "type": "string",
                                  "description": "Second capture (.csv or .tracy) to diff against. Enables regression-diff mode." },
                    "dir": { "type": "string",
                             "description": "Directory of trace CSVs, relative to root. Default \"debug\"." },
                    "top": { "type": "integer", "description": "Rows to show. Default 15." },
                    "sort_by": { "type": "string", "enum": ["total", "mean", "max", "count"],
                                 "description": "Sort key (single-file mode). Default \"total\". Use \"max\" for hitch reports." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 1200." }
                }
            }),
            handler: Box::new(move |args| trace::summary(&root_trace, args)),
        },
        mcp::Tool {
            name: "trace_profile",
            description: "Tracy hitch workflow in one call: trace_summary with sort_by=max (default), \
                          diff_map blast radius vs git ref, and index_stale freshness check. Use when \
                          the user attaches a .tracy capture and reports stutter/hitches.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "file": { "type": "string",
                              "description": "Trace file (.csv or .tracy). Default: newest in dir." },
                    "baseline": { "type": "string",
                                  "description": "Optional second capture for regression diff inside trace_summary." },
                    "dir": { "type": "string", "description": "Trace directory relative to root. Default \"debug\"." },
                    "git_ref": { "type": "string",
                                 "description": "Git ref for diff_map and index_stale. Default \"HEAD\"." },
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Subdirs for diff_map. Default: .wordkeep/config.json default_paths, else src only." },
                    "top": { "type": "integer", "description": "Zone rows in trace section. Default 18." },
                    "diff_max": { "type": "integer", "description": "Max changed symbols in diff_map section. Default 25." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens for the combined report. Default 2400." }
                }
            }),
            handler: Box::new(move |args| trace_profile::build(&root_trace_profile, args)),
        },
        mcp::Tool {
            name: "runtime_snapshot",
            description: "Summarize the latest Wordkeep Runtime Memory Health census or a bounded \
                          capture: process envelope, Flecs/Jolt/pools, largest mappings, quality \
                          labels, and hints. Reads local capture files; performs no network request.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "capture": { "type": "string",
                                 "description": "Capture id (digits) or `live` (default)." },
                    "top": { "type": "integer",
                             "description": "Maximum mappings/pools/hints to show. Default 12, max 64." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 1600." }
                }
            }),
            handler: Box::new(move |args| runtime::snapshot(&root_runtime_snapshot, args)),
        },
        mcp::Tool {
            name: "memory_diff",
            description: "Compare two Runtime Health snapshots by capture id. Reports signed \
                          RSS/VA/Flecs/Jolt deltas plus pool occupancy and mapping-kind changes; \
                          does not call VA gaps allocator fragmentation. Produce captures via \
                          wiki Health → Runtime → Capture (or Betwixt `.wordkeep/runtime/latest.json` \
                          for live). Soft-route after Tracy hitch hunts: capture before/after, \
                          then memory_diff(base, current).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "base": { "type": "string", "description": "Baseline capture id (digits)." },
                    "current": { "type": "string",
                                 "description": "Current capture id or `live`. Default `live`." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 1600." }
                },
                "required": ["base"]
            }),
            handler: Box::new(move |args| runtime::memory_diff(&root_memory_diff, args)),
        },
        mcp::Tool {
            name: "locality_hotspots",
            description: "Return token-budgeted PMC/ETW/perf address hotspots from a Runtime \
                          Health snapshot. If samples are absent, explicitly reports unavailable; \
                          it never infers cache locality from virtual-address adjacency. Enable \
                          PMC/ETW/perf sampling in wiki Health → Runtime before Capture; otherwise \
                          use runtime_snapshot / memory_diff for census-only.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "capture": { "type": "string",
                                 "description": "Capture id (digits) or `live` (default)." },
                    "top": { "type": "integer", "description": "Rows to show. Default 12, max 64." },
                    "min_samples": { "type": "integer",
                                     "description": "Minimum attributed samples per row. Default 1." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 1600." }
                }
            }),
            handler: Box::new(move |args| runtime::locality_hotspots(&root_locality_hotspots, args)),
        },
        mcp::Tool {
            name: "integration_hooks",
            description: "Search curated cross-subsystem call sites from .wordkeep/integration-hooks.md \
                          (cross-subsystem wiring). Query uses AND first, then OR/scored fallback; \
                          empty results include a ## heading vocabulary hint. Optional from/to runs \
                          call_path to verify or explore ad-hoc chains.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string",
                               "description": "Substring filter on hook text (tags, symbol names, subsystems)." },
                    "from": { "type": "string", "description": "Filter hooks mentioning this symbol; with \"to\", also run call_path." },
                    "to": { "type": "string", "description": "Filter hooks mentioning this symbol; with \"from\", also run call_path." },
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Subdirs for call_path verification. Default: .wordkeep/config.json default_paths, else src only." },
                    "max_depth": { "type": "integer", "description": "call_path max hops when from+to set. Default 8." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 1200." }
                }
            }),
            handler: Box::new(move |args| integration_hooks::find(&root_hooks, args)),
        },
        mcp::Tool {
            name: "index_stale",
            description: "Detect when wordkeep on-disk indexes (call_graph, knowledge chunks) may lag \
                          git changes. Recommends rebuilding wordkeep and reloading the MCP client \
                          when stale. Pass mode:\"scip_refresh\" or refresh_scip:true to refresh the \
                          SCIP semantic overlay (supports MCP async tasks).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "ref": { "type": "string",
                             "description": "Git revision to compare against. Default \"HEAD\"." },
                    "mode": { "type": "string",
                              "description": "Optional: \"health\" or \"scip_refresh\"." },
                    "refresh_scip": { "type": "boolean",
                                      "description": "Force SCIP overlay re-ingest." },
                    "generate_scip": { "type": "boolean",
                                       "description": "Run scip-clang / rust-analyzer scip before re-ingesting." }
                }
            }),
            handler: Box::new(move |args| index_stale::check(&root_stale, args)),
        },
        mcp::Tool {
            name: "index_health",
            description: "Profile coverage health: list path_profiles (and which roots exist on disk), \
                          sample web/ and tools/ sources outside all profiles, suggest profile names \
                          for git changes outside coverage, and report proactive index staleness. \
                          Pass mode:\"scip_refresh\" or refresh_scip:true to refresh SCIP overlay \
                          (supports MCP async tasks).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "ref": { "type": "string",
                             "description": "Git revision for change/stale checks. Default \"HEAD\"." },
                    "mode": { "type": "string",
                              "description": "Optional; \"health\" (default) or \"scip_refresh\"." },
                    "refresh_scip": { "type": "boolean",
                                      "description": "Force SCIP overlay re-ingest before health report." },
                    "generate_scip": { "type": "boolean",
                                       "description": "Run scip-clang / rust-analyzer scip before re-ingesting." }
                }
            }),
            handler: Box::new(move |args| index_stale::health(&root_index_health, args)),
        },
        mcp::Tool {
            name: "stats",
            description: "Report tokens Wordkeep actually returned into agent context. \
                          Default window is the last 30 days of workspace events.jsonl, ranked by \
                          returned tokens, with trunc/invalid/not_found counts. Scanned bytes/4 \
                          stays as a labeled counterfactual, not a bill. Pass since_days 0 for \
                          lifetime savings.json aggregates. Pass \"format\": \"json\" for \
                          machine-readable output. Pass \"reset\": true to zero counters.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "reset": { "type": "boolean",
                               "description": "Zero all counters and restart tracking. Default false." },
                    "insights": { "type": "boolean",
                                  "description": "Append improvement-signals section (text format). Default true." },
                    "format": { "type": "string",
                                "description": "\"text\" (default) or \"json\"." },
                    "since_days": { "type": "integer",
                                    "description": "Window in days over events.jsonl. Default 30. 0 = lifetime aggregates." },
                    "workspace": { "type": "string",
                                   "description": "Workspace id filter for JSON percentiles; defaults to current workspace." }
                }
            }),
            handler: Box::new(stats::report),
        },
        mcp::Tool {
            name: "mas_post",
            description: "Append a compact entry to a Recursive-MAS session blackboard for \
                          subagent handoff (Planner/Critic/Solver). Pass summary plus optional \
                          claims, decisions, open_questions, anchors (file:line), handoff_to, \
                          tags, and approved. Server stamps id/round/ts and enforces a per-entry \
                          token cap (default ~400, env WORDKEEP_MAS_ENTRY_TOKENS).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "session": { "type": "string",
                                 "description": "Session slug [A-Za-z0-9._-]. Required." },
                    "role": { "type": "string",
                              "description": "Agent role (planner, critic, solver, …). Required." },
                    "summary": { "type": "string",
                                 "description": "Compact state summary for the next agent. Required." },
                    "claims": { "type": "array", "items": { "type": "string" },
                                "description": "Optional factual claims." },
                    "decisions": { "type": "array", "items": { "type": "string" },
                                   "description": "Optional decisions made." },
                    "open_questions": { "type": "array", "items": { "type": "string" },
                                        "description": "Optional unresolved questions." },
                    "anchors": { "type": "array", "items": { "type": "string" },
                                 "description": "Optional file:line refs." },
                    "commands": { "type": "array", "items": { "type": "string" },
                                  "description": "Optional shell/commands to preserve across sessions." },
                    "constraints": { "type": "array", "items": { "type": "string" },
                                     "description": "Optional hard constraints for the next agent." },
                    "kind": { "type": "string",
                              "description": "note (default ~400 tok) or handoff (~1600 tok; overflow spills to notes)." },
                    "note_ref": { "type": "string",
                                  "description": "Optional link to a spilled/full note path." },
                    "handoff_to": { "type": "string",
                                    "description": "Role that should read this entry next." },
                    "tags": { "type": "array", "items": { "type": "string" },
                              "description": "Optional filter tags." },
                    "approved": { "type": "boolean",
                                  "description": "Convergence signal (e.g. critic approval)." },
                    "max_rounds": { "type": "integer",
                                    "description": "Set recursion budget when creating session. Default 3." }
                },
                "required": ["session", "role", "summary"]
            }),
            handler: Box::new(move |args| mas::post(&root_mas_post, args)),
        },
        mcp::Tool {
            name: "mas_read",
            description: "Read a Recursive-MAS session blackboard, token-budgeted, newest-first. \
                          Filter by recipient (matches handoff_to), role, round, tag, or since_id. \
                          Use instead of re-pasting prior agent output between subagent spawns.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "session": { "type": "string", "description": "Session slug. Required." },
                    "recipient": { "type": "string",
                                   "description": "Filter entries whose handoff_to matches." },
                    "role": { "type": "string", "description": "Filter by posting role." },
                    "round": { "type": "integer", "description": "Filter by recursion round." },
                    "tag": { "type": "string", "description": "Filter by tag." },
                    "since_id": { "type": "integer",
                                  "description": "Only entries with id greater than this." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return. Default 1200." }
                },
                "required": ["session"]
            }),
            handler: Box::new(move |args| mas::read(&root_mas_read, args)),
        },
        mcp::Tool {
            name: "mas_status",
            description: "Recursion bookkeeping for a Recursive-MAS session: round, per-role \
                          entry counts, rounds remaining, entry token cap, and a convergence hint. \
                          Pass advance_round: true to increment the round (closes the loop). \
                          Creates the session if missing.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "session": { "type": "string", "description": "Session slug. Required." },
                    "max_rounds": { "type": "integer",
                                    "description": "Recursion budget when creating session. Default 3." },
                    "advance_round": { "type": "boolean",
                                       "description": "Increment round after the current loop. Default false." }
                },
                "required": ["session"]
            }),
            handler: Box::new(move |args| mas::status(&root_mas_status, args)),
        },
        mcp::Tool {
            name: "mas_finalize",
            description: "Mark a Recursive-MAS session final, store the consolidated result, and \
                          optionally promote it to .wordkeep/notes/ via knowledge_upsert so \
                          knowledge_search can recall the decision later. Also emits a paste-ready \
                          next-session handoff prompt by default.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "session": { "type": "string", "description": "Session slug. Required." },
                    "result": { "type": "string",
                                "description": "Final consolidated answer. Required." },
                    "promote": { "type": "boolean",
                                 "description": "Write result to .wordkeep/notes/. Default from config mas.auto_promote, else false." },
                    "include_handoff_prompt": { "type": "boolean",
                                 "description": "Append paste-ready next-session prompt. Default true." },
                    "note_path": { "type": "string",
                                   "description": "Relative note path when promote is true. Default .wordkeep/notes/mas-<session>.md." },
                    "note_heading": { "type": "string",
                                      "description": "Section heading when promote is true." },
                    "effects": { "type": "string",
                                 "enum": ["commit", "recover"],
                                 "description": "When the session has pending effect_session writes, required: commit (keep writes) or recover (LIFO revert before finalize)." }
                },
                "required": ["session", "result"]
            }),
            handler: Box::new(move |args| mas::finalize(&root_mas_finalize, args)),
        },
        mcp::Tool {
            name: "session_handoff",
            description: "Format a deterministic, paste-ready next-session prime prompt from MAS \
                          state, unresolved defects, recent gate runs, anchors, commands, and \
                          constraints. Works for already-finalized sessions; may finalize+promote \
                          in one call when finalize:true. Opt-in optical/timeline_png appends a \
                          MAS chronology PNG + OCR skim; session JSON + spill notes stay SoT.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "session": { "type": "string", "description": "Optional MAS session slug; defaults to latest workspace session or workspace-level handoff when omitted." },
                    "result": { "type": "string", "description": "Optional goal/result override." },
                    "finalize": { "type": "boolean", "description": "Also finalize the session. Default false." },
                    "promote": { "type": "boolean", "description": "When finalize, promote to notes." },
                    "note_path": { "type": "string" },
                    "note_heading": { "type": "string" },
                    "effects": { "type": "string",
                                 "enum": ["commit", "recover"],
                                 "description": "When finalize:true and pending effect_session writes exist." },
                    "optical": { "type": "boolean",
                                 "description": "Opt-in MAS timeline PNG + OCR skim (default false)." },
                    "timeline_png": { "type": "boolean",
                                     "description": "Alias for optical:true (VLM-first clients)." },
                    "optical_mode": { "type": "string",
                                     "description": "tiny|small|base|large for timeline pages." },
                    "optical_gpu": { "type": "boolean",
                                    "description": "Prefer Copper deepseek-ocr for timeline decode." },
                    "optical_max_pages": { "type": "integer",
                                          "description": "Max timeline PNG pages (default 4)." }
                }
            }),
            handler: Box::new(move |args| mas::session_handoff(&root_session_handoff, args)),
        },
        mcp::Tool {
            name: "mas_timeline",
            description: "VLM-first MAS chronology: forces optical timeline PNG + OCR skim for a \
                          session (same bundle as session_handoff with optical:true). Exact session \
                          JSON and spill note_ref Markdown remain Source of Truth.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "session": { "type": "string", "description": "Optional MAS session slug; defaults when omitted." },
                    "result": { "type": "string" },
                    "optical_mode": { "type": "string" },
                    "optical_gpu": { "type": "boolean" },
                    "optical_max_pages": { "type": "integer" }
                }
            }),
            handler: Box::new(move |args| mas::mas_timeline(&root_mas_timeline, args)),
        },
        mcp::Tool {
            name: "defect_upsert",
            description: "Create or update a structured defect in .wordkeep/defects.json \
                          (open|gated|eyeball_fail|done). Open eyeball defects are boosted in \
                          knowledge_search so they outrank stale gate-passed prose.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Stable id; auto-generated when omitted." },
                    "summary": { "type": "string", "description": "Short defect summary. Required." },
                    "status": { "type": "string", "description": "open|gated|eyeball_fail|done. Default open." },
                    "subsystem": { "type": "string" },
                    "acceptance": { "type": "array", "items": { "type": "string" } },
                    "evidence": { "type": "array", "items": { "type": "string" } },
                    "anchors": { "type": "array", "items": { "type": "string" } },
                    "tags": { "type": "array", "items": { "type": "string" } }
                },
                "required": ["summary"]
            }),
            handler: Box::new(move |args| defects::upsert(&root_defect_upsert, args)),
        },
        mcp::Tool {
            name: "defect_list",
            description: "List defects (default: digest of unresolved). Digest summarizes counts by \
                          status/subsystem and shows top entries. Pass digest:false or format:\"full\" \
                          for the detailed list. Ordered eyeball_fail → open → gated → done.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "digest": { "type": "boolean",
                                "description": "Digest summary (default true). false = full list." },
                    "format": { "type": "string", "enum": ["digest", "full"],
                                "description": "Output format; overrides digest when set. Default digest." },
                    "max": { "type": "integer",
                             "description": "Max rows in digest top list. Default 10." },
                    "include_done": { "type": "boolean", "description": "Include done defects. Default false." },
                    "status": { "type": "string" },
                    "subsystem": { "type": "string" },
                    "tag": { "type": "string" },
                    "query": { "type": "string" },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens to return (clips output)." }
                }
            }),
            handler: Box::new(move |args| defects::list(&root_defect_list, args)),
        },
        mcp::Tool {
            name: "shrift_list",
            description: "List /shrift idea-keeper notes under .wordkeep/notes/shrift/ \
                          (digest by default). Filter by status/freshness/tag/query. \
                          semantic:true re-ranks with local hybrid similarity.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "digest": { "type": "boolean", "description": "Digest summary (default true)." },
                    "status": { "type": "string", "description": "seed|sprouted|planned|implemented|archived" },
                    "freshness": { "type": "string", "description": "fresh|due|stale|dormant" },
                    "tag": { "type": "string" },
                    "query": { "type": "string" },
                    "semantic": { "type": "boolean", "description": "Hybrid similarity rank. Default false." },
                    "max": { "type": "integer" },
                    "token_budget": { "type": "integer" }
                }
            }),
            handler: Box::new(move |args| shrift::list(&root_shrift_list, args)),
        },
        mcp::Tool {
            name: "shrift_show",
            description: "Show one /shrift idea (frontmatter + body) with similar-idea \
                          warnings and suggested docs/designs links (confirm before writing).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "slug": { "type": "string", "description": "Idea slug. Required." }
                },
                "required": ["slug"]
            }),
            handler: Box::new(move |args| shrift::show(&root_shrift_show, args)),
        },
        mcp::Tool {
            name: "shrift_upsert",
            description: "Capture a new /shrift idea (status seed) or update an existing slug. \
                          Emits dedupe warnings; does not block on similarity.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "title": { "type": "string", "description": "Idea title. Required." },
                    "body": { "type": "string" },
                    "slug": { "type": "string", "description": "When set, update that idea." },
                    "tags": { "type": "array", "items": { "type": "string" } },
                    "source": { "type": "string", "description": "Default shrift." }
                },
                "required": ["title"]
            }),
            handler: Box::new(move |args| shrift::upsert(&root_shrift_upsert, args)),
        },
        mcp::Tool {
            name: "shrift_touch",
            description: "Refresh an idea's touched date (keeps it fresh) and rewrite the ledger.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "slug": { "type": "string", "description": "Idea slug. Required." }
                },
                "required": ["slug"]
            }),
            handler: Box::new(move |args| shrift::touch(&root_shrift_touch, args)),
        },
        mcp::Tool {
            name: "shrift_review",
            description: "Due/stale/dormant review queue plus the 1–3 stalest seed/sprouted \
                          ideas for /handoff surfacing.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "max": { "type": "integer", "description": "Max queue rows. Default 20." }
                }
            }),
            handler: Box::new(move |args| shrift::review(&root_shrift_review, args)),
        },
        mcp::Tool {
            name: "shrift_status",
            description: "Set idea lifecycle status (seed|sprouted|planned|implemented|archived). \
                          Dormant archive requires archive_reason. Optional links[] / tags[] write \
                          accepted design-doc links or frontmatter tags after user confirm.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "slug": { "type": "string" },
                    "status": { "type": "string" },
                    "archive_reason": { "type": "string" },
                    "links": { "type": "array", "items": { "type": "string" } },
                    "tags": { "type": "array", "items": { "type": "string" },
                              "description": "Replace idea tags when provided (same store as wiki tags)." }
                },
                "required": ["slug", "status"]
            }),
            handler: Box::new(move |args| shrift::status(&root_shrift_status, args)),
        },
        mcp::Tool {
            name: "shrift_bookmark",
            description: "Toggle a local idea bookmark (.wordkeep/shrift-bookmarks.json; \
                          Turso/libSQL migration target for wiki user-state).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "slug": { "type": "string" },
                    "on": { "type": "boolean", "description": "Force on/off; omit to toggle." }
                },
                "required": ["slug"]
            }),
            handler: Box::new(move |args| shrift::bookmark(&root_shrift_bookmark, args)),
        },
        mcp::Tool {
            name: "run_record",
            description: "Record gate/run metadata only (never executes commands). Prefer the \
                          `wordkeep run-record` CLI from shell gates when MCP is unavailable.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "command": { "type": "string", "description": "Command string that was run. Required." },
                    "status": { "type": "string", "description": "running|passed|failed|cancelled." },
                    "exit_code": { "type": "integer" },
                    "duration_ms": { "type": "integer" },
                    "summary": { "type": "string" },
                    "log_path": { "type": "string" },
                    "key_failures": { "type": "array", "items": { "type": "string" } },
                    "artifacts": { "type": "array", "items": { "type": "string" } },
                    "tags": { "type": "array", "items": { "type": "string" } },
                    "defect_ids": { "type": "array", "items": { "type": "string" } }
                },
                "required": ["command"]
            }),
            handler: Box::new(move |args| runs::record(&root_run_record, args)),
        },
        mcp::Tool {
            name: "tacet",
            description: "Workspace silence latch for `/tacet`: while enabled, durable write \
                          tools (capabilities effects) refuse with tacet_suppressed. Pass \
                          enabled true/false to set; mode turn|session (default session) when \
                          enabling; status true or omit enabled to query. The tacet tool itself \
                          is never suppressed.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "enabled": { "type": "boolean",
                                 "description": "Set latch on/off. Omit with status to query." },
                    "mode": { "type": "string", "enum": ["session", "turn"],
                              "description": "Latch mode when enabling. Default session." },
                    "status": { "type": "boolean",
                                "description": "When true (or enabled omitted), return current state." }
                }
            }),
            handler: Box::new(move |args| tacet::run(&root_tacet, args)),
        },
        mcp::Tool {
            name: "run_history",
            description: "List recent run records; flags missing logs/artifacts.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "status": { "type": "string" },
                    "tag": { "type": "string" },
                    "limit": { "type": "integer", "description": "Max runs to show. Default 20." }
                }
            }),
            handler: Box::new(move |args| runs::history(&root_run_history, args)),
        },
        mcp::Tool {
            name: "artifact_index",
            description: "Index metadata under configured artifact_roots (path/mtime/size/type, \
                          PNG dimensions, shallow JSON keys). Indexes evidence; does NOT grade images. \
                          Never follows symlinks outside the workspace.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "roots": { "type": "array", "items": { "type": "string" },
                               "description": "Override artifact_roots from config." },
                    "query": { "type": "string" },
                    "kind": { "type": "string" },
                    "newest": { "type": "boolean" },
                    "refresh": { "type": "boolean", "description": "Rescan roots. Default false (use cache)." },
                    "limit": { "type": "integer" },
                    "token_budget": { "type": "integer" }
                }
            }),
            handler: Box::new(move |args| artifacts::index(&root_artifact_index, args)),
        },
        mcp::Tool {
            name: "session_pressure",
            description: "Heuristic context-pressure proxy (low|medium|high|critical) from tool \
                          events since last durable handoff, error/truncation rate, MAS open \
                          questions/round budget, unresolved defects, and failed runs. Host turn \
                          count / true context-window usage is unavailable.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "session": { "type": "string", "description": "Optional MAS session to include in scoring." }
                }
            }),
            handler: Box::new(move |args| session_pressure::report(&root_session_pressure, args)),
        },
        mcp::Tool {
            name: "commit_scope",
            description: "Read-only: group git status --porcelain paths by configured commit_scopes \
                          (collapsing large per-scope file lists) and warn about secrets, generated \
                          dirs, binaries, and large files. Supports token_budget (default 1600) and \
                          continuation paging. Skips commit_ignore prefixes (default .cache/, target/, \
                          node_modules/). Never stages or commits.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "large_file_bytes": { "type": "integer",
                                          "description": "Override large-file warning threshold." },
                    "max_per_scope": { "type": "integer",
                                       "description": "Max tracked files shown per scope before collapsing to directory counts. Default 20." },
                    "token_budget": { "type": "integer",
                                      "description": "Approx max tokens per page. Default 1600." },
                    "continuation": continuation::schema_prop()
                }
            }),
            handler: Box::new(move |args| commit_scope::propose(&root_commit_scope, args)),
        },
        mcp::Tool {
            name: "profile_upsert",
            description: "Propose or persist a path_profiles entry in .wordkeep/config.json so \
                          symbol tools can search a new tree via profile:\"name\". Default mode \
                          propose is dry-run; mode apply writes path_profiles, profile_hints, and \
                          commit_scopes. Derives the profile name from paths (web/bifrost → bifrost). \
                          Optional symbol scans unprofiled web/*, tools/*, assets/scripts for hits. \
                          Never changes default_profile unless set_default:true.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "mode": { "type": "string", "enum": ["propose", "apply"],
                              "description": "propose (default) dry-run; apply writes config.json." },
                    "paths": { "type": "array", "items": { "type": "string" },
                               "description": "Repo-relative roots to include (e.g. web/bifrost)." },
                    "name": { "type": "string",
                              "description": "Profile name. Default: deepest path segment." },
                    "hints": { "type": "array", "items": { "type": "string" },
                               "description": "Extra profile_hints keywords." },
                    "symbol": { "type": "string",
                                "description": "If paths omitted, discover unprofiled trees where this symbol hits." },
                    "query": { "type": "string",
                               "description": "Optional tokens to seed profile_hints." },
                    "force": { "type": "boolean",
                               "description": "Overwrite an existing profile name. Default false." },
                    "set_default": { "type": "boolean",
                                     "description": "Also set default_profile to this name. Default false." }
                }
            }),
            handler: Box::new(move |args| profile_upsert::run(&root_profile_upsert, args)),
        },
    ];
    raw_tools.extend(task_lan::mcp_tools(root_task_lan));
    raw_tools.extend(izakaya::mcp_tools(root_izakaya));

    let active_toolset = mcp::Toolset::from_env();
    let discover_tool = mcp::build_tool_discover(&raw_tools, active_toolset);
    raw_tools.push(discover_tool);

    stats::init_registry(raw_tools.iter().map(|t| t.name).collect());

    let all_tools: Vec<mcp::Tool> = raw_tools
        .into_iter()
        .map(|t| {
            let name = t.name;
            mcp::Tool {
                name: t.name,
                description: t.description,
                input_schema: t.input_schema,
                handler: instrument(name, t.handler),
            }
        })
        .collect();
    let (tools, hidden_tools) = mcp::partition_tools(all_tools, active_toolset);

    const README_RESOURCE: &str = include_str!("../README.md");
    const CAPABILITIES_RESOURCE: &str = include_str!("../resources/capabilities.json");
    let resources = vec![
        mcp::Resource {
            uri: "wordkeep://readme",
            name: "Wordkeep README",
            description: "Canonical Wordkeep README (also accepted as wordkeep://README).",
            mime_type: "text/markdown",
            text: README_RESOURCE,
        },
        mcp::Resource {
            uri: "wordkeep://capabilities",
            name: "Wordkeep capabilities manifest",
            description: "Static effect/coeffect manifest for write tools (FIG-2026-005 Phase 2).",
            mime_type: "application/json",
            text: CAPABILITIES_RESOURCE,
        },
    ];
    let resource_templates = mcp::default_resource_templates();

    let server = mcp::Server {
        tools,
        hidden_tools,
        resources,
        resource_templates,
        server_name: "wordkeep".to_string(),
        server_version: env!("CARGO_PKG_VERSION").to_string(),
        workspace_root: root_server,
    };

    // Prefetch GGUF in the background so MCP tools are available immediately;
    // first decide that needs engines waits on the single-flight load.
    #[cfg(feature = "ereshkigal")]
    if config::semif_enabled(&root_prefetch) && config::semif_backend(&root_prefetch) != "heuristic"
    {
        let root_bg = root_prefetch.clone();
        std::thread::Builder::new()
            .name("semif-prefetch".into())
            .spawn(move || match semif_gguf::ensure_loaded(&root_bg) {
                Ok(()) => eprintln!("[wordkeep] semif engines prefetched (warm, bg)"),
                Err(e) => eprintln!("[wordkeep] semif prefetch skipped: {e}"),
            })
            .ok();
    }

    // Initialize per-workspace SQLite store, emit one-time legacy JSON cleanup
    // notice if old monolithic DiskMaps remain, and start debounced watcher in
    // background so MCP startup stays instant.
    if let Ok(st) = store::Store::open(&server.workspace_root) {
        st.maybe_emit_legacy_cleanup_notice();
    }
    let watcher_disabled = std::env::var("WORDKEEP_DISABLE_WATCHER")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let _watcher_stop = if !watcher_disabled {
        let (stop_tx, stop_rx) = std::sync::mpsc::channel::<()>();
        let root_watch = server.workspace_root.clone();
        let _ = std::thread::Builder::new()
            .name("wordkeep-watcher".into())
            .spawn(move || {
                // Best-effort startup GC of deleted files in background.
                if let Ok(st) = store::Store::open(&root_watch) {
                    let _ = st.gc_missing_files();
                }
                match store::start_watcher(&root_watch, std::time::Duration::from_millis(250)) {
                    Ok(_handle) => {
                        let _ = stop_rx.recv();
                    }
                    Err(e) => {
                        eprintln!("[wordkeep] watcher disabled: {e}");
                    }
                }
            });
        Some(stop_tx)
    } else {
        None
    };

    if let Err(e) = server.run() {
        eprintln!("[wordkeep] fatal: {e}");
        std::process::exit(1);
    }
}
