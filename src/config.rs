//! Workspace defaults from `.wordkeep/config.json` at the repo root.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::walk;

pub const CONFIG_REL: &str = ".wordkeep/config.json";

/// Reject absolute paths and `..` traversal. Returns a normalized forward-slash path.
pub fn validate_rel_path(rel: &str) -> Result<String, String> {
    let norm = rel.trim().replace('\\', "/");
    if norm.is_empty() {
        return Err("path must not be empty".into());
    }
    if Path::new(&norm).is_absolute() || norm.starts_with('/') {
        return Err(format!("path must be relative to --root: {norm}"));
    }
    // Reject drive-letter prefixes (e.g. C: or C:/) on all platforms.
    if norm.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && norm.as_bytes().get(1) == Some(&b':')
    {
        return Err(format!("path must be relative to --root: {norm}"));
    }
    if norm.split('/').any(|c| c == "..") {
        return Err("path must not contain ..".into());
    }
    Ok(norm)
}

/// Validate every entry in a tool `paths` array.
pub fn normalize_search_paths(paths: &[String]) -> Result<Vec<String>, String> {
    paths.iter().map(|p| validate_rel_path(p)).collect()
}

/// Load `.wordkeep/config.json` as a JSON value (or `None` if missing/invalid).
pub fn load_config(root: &Path) -> Option<Value> {
    let path = root.join(CONFIG_REL);
    let raw = std::fs::read_to_string(&path).ok()?;
    serde_json::from_str(&raw).ok()
}

fn string_vec(v: &Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

/// Named path profile: `path_profiles.<name>` → list of relative roots.
pub fn profile_paths(root: &Path, name: &str) -> Option<Vec<String>> {
    let cfg = load_config(root)?;
    let profiles = cfg.get("path_profiles")?.as_object()?;
    let arr = profiles.get(name)?.as_array()?;
    let paths: Vec<String> = arr
        .iter()
        .filter_map(|x| x.as_str().map(String::from))
        .collect();
    if paths.is_empty() {
        None
    } else {
        Some(paths)
    }
}

/// `default_profile` from config, if set.
pub fn default_profile(root: &Path) -> Option<String> {
    load_config(root).and_then(|v| {
        v.get("default_profile")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
    })
}

/// Infer a profile from `profile_hints` keywords against a query string.
/// First matching hint wins (deterministic order of object keys as stored).
pub fn infer_profile(root: &Path, query: &str) -> Option<String> {
    let cfg = load_config(root)?;
    let hints = cfg.get("profile_hints")?.as_object()?;
    let q = query.to_ascii_lowercase();
    // Collect and sort keys for determinism (serde_json Map is ordered insertion).
    let mut keys: Vec<&String> = hints.keys().collect();
    keys.sort();
    for key in keys {
        let Some(arr) = hints.get(key).and_then(Value::as_array) else {
            continue;
        };
        for kw in arr.iter().filter_map(Value::as_str) {
            if !kw.is_empty() && q.contains(&kw.to_ascii_lowercase()) {
                return Some(key.clone());
            }
        }
    }
    None
}

/// Resolve search paths:
/// explicit `paths` → explicit `profile` → keyword-inferred profile (via `hint`)
/// → `default_profile` paths → `default_paths` → `["src"]`.
pub fn paths_from_args(root: &Path, args: &Value) -> Result<Vec<String>, String> {
    paths_from_args_with_hint(root, args, None)
}

/// Like [`paths_from_args`], but optionally uses `hint` for keyword profile inference.
pub fn paths_from_args_with_hint(
    root: &Path,
    args: &Value,
    hint: Option<&str>,
) -> Result<Vec<String>, String> {
    if let Some(arr) = args.get("paths").and_then(Value::as_array) {
        let raw: Vec<String> = arr
            .iter()
            .filter_map(|x| x.as_str().map(String::from))
            .collect();
        if !raw.is_empty() {
            return normalize_search_paths(&raw);
        }
    }
    if let Some(name) = args
        .get("profile")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let Some(p) = profile_paths(root, name) else {
            return Err(format!("unknown path profile {name:?}"));
        };
        if p.is_empty() {
            return Err(format!("path profile {name:?} is empty"));
        }
        return normalize_search_paths(&p);
    }
    // Keyword inference when a hint is provided (e.g. symbol name / query).
    if let Some(h) = hint.filter(|s| !s.is_empty()) {
        if let Some(name) = infer_profile(root, h) {
            if let Some(p) = profile_paths(root, &name) {
                return normalize_search_paths(&p);
            }
        }
    }
    if let Some(name) = default_profile(root) {
        if let Some(p) = profile_paths(root, &name) {
            return normalize_search_paths(&p);
        }
    }
    Ok(default_paths(root))
}

/// Resolve `roots` for knowledge_search / upsert indexing.
pub fn doc_roots_from_args(root: &Path, args: &Value) -> Result<Vec<String>, String> {
    if let Some(arr) = args.get("roots").and_then(Value::as_array) {
        let raw: Vec<String> = arr
            .iter()
            .filter_map(|x| x.as_str().map(String::from))
            .collect();
        if !raw.is_empty() {
            return normalize_search_paths(&raw);
        }
    }
    if let Some(cfg) = load_config(root) {
        let defaults = string_vec(&cfg, "default_doc_roots");
        if !defaults.is_empty() {
            return normalize_search_paths(&defaults);
        }
    }
    Ok(vec![
        ".cursor/rules".into(),
        "docs".into(),
        ".github".into(),
        "README.md".into(),
    ])
}

/// Configured artifact roots (relative); empty if unset.
pub fn artifact_roots(root: &Path) -> Vec<String> {
    load_config(root)
        .map(|cfg| string_vec(&cfg, "artifact_roots"))
        .unwrap_or_default()
}

/// Extra knowledge write roots beyond the built-in allowlist.
pub fn knowledge_write_roots(root: &Path) -> Vec<String> {
    load_config(root)
        .map(|cfg| string_vec(&cfg, "knowledge_write_roots"))
        .unwrap_or_default()
}

/// Named commit scopes: `commit_scopes.<name>` → path prefixes.
pub fn commit_scopes(root: &Path) -> Vec<(String, Vec<String>)> {
    let Some(cfg) = load_config(root) else {
        return Vec::new();
    };
    let Some(obj) = cfg.get("commit_scopes").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut out: Vec<(String, Vec<String>)> = obj
        .iter()
        .map(|(k, v)| {
            let paths = v
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            (k.clone(), paths)
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Large-file warning threshold in bytes for commit_scope (default 5 MiB).
pub fn large_file_bytes(root: &Path) -> u64 {
    load_config(root)
        .and_then(|cfg| cfg.get("large_file_bytes").and_then(Value::as_u64))
        .unwrap_or(5 * 1024 * 1024)
}

/// Path prefixes `commit_scope` drops from porcelain (default `.cache/`, `target/`,
/// `node_modules/` when the key is absent). An explicit empty array disables filtering.
pub fn commit_ignore(root: &Path) -> Vec<String> {
    match load_config(root) {
        Some(cfg) if cfg.get("commit_ignore").is_some() => string_vec(&cfg, "commit_ignore"),
        _ => vec![".cache/".into(), "target/".into(), "node_modules/".into()],
    }
}

/// Whether mas_finalize should auto-promote when `promote` is omitted.
pub fn mas_auto_promote(root: &Path) -> bool {
    load_config(root)
        .and_then(|cfg| {
            cfg.get("mas")
                .and_then(|m| m.get("auto_promote"))
                .and_then(Value::as_bool)
        })
        .unwrap_or(false)
}

/// Token cap for `kind: "handoff"` MAS entries (default 1600).
pub fn mas_handoff_tokens(root: &Path) -> usize {
    load_config(root)
        .and_then(|cfg| {
            cfg.get("mas")
                .and_then(|m| m.get("handoff_tokens"))
                .and_then(Value::as_u64)
        })
        .map(|n| n as usize)
        .unwrap_or(1600)
}

/// Whether SemIf / `semantic_decide` is enabled (default true).
pub fn semif_enabled(root: &Path) -> bool {
    load_config(root)
        .and_then(|cfg| {
            cfg.get("semif")
                .and_then(|m| m.get("enabled"))
                .and_then(Value::as_bool)
        })
        .unwrap_or(true)
}

/// Optical Compression Tier (OCT): default-off until the 10× eval gate promotes.
/// Config: `optical.enabled` or env `WORDKEEP_OPTICAL=1`.
pub fn optical_default_enabled(root: &Path) -> bool {
    if let Ok(s) = std::env::var("WORDKEEP_OPTICAL") {
        let t = s.trim();
        if t == "1" || t.eq_ignore_ascii_case("true") || t.eq_ignore_ascii_case("on") {
            return true;
        }
        if t == "0" || t.eq_ignore_ascii_case("false") || t.eq_ignore_ascii_case("off") {
            return false;
        }
    }
    load_config(root)
        .and_then(|cfg| {
            cfg.get("optical")
                .and_then(|m| m.get("enabled"))
                .and_then(Value::as_bool)
        })
        .unwrap_or(false)
}

/// Max text/vision compression ratio for promote-able optical skims (default 10).
pub fn optical_max_ratio(root: &Path) -> Option<f64> {
    if let Ok(s) = std::env::var("WORDKEEP_OPTICAL_MAX_RATIO") {
        if let Ok(v) = s.trim().parse::<f64>() {
            return Some(v.clamp(1.0, 20.0));
        }
    }
    load_config(root).and_then(|cfg| {
        cfg.get("optical")
            .and_then(|m| m.get("max_ratio"))
            .and_then(Value::as_f64)
            .map(|v| v.clamp(1.0, 20.0))
    })
}

/// Default backend when `semif.backend` is omitted.
///
/// `auto` = healthy Copper → healthy Aeron → ereshkigal GGUF → heuristic
/// (resolved in `semif::resolve_scorer`). Explicit `WORDKEEP_SEMIF_BACKEND` wins.
pub fn default_semif_backend() -> String {
    "auto".into()
}

/// Myridos / remote `ereshkigal serve --http` base URL.
/// `ERESHKIGAL_REMOTE_URL` wins, then `semif.remote_url`, else `http://10.55.0.2:8786`.
pub fn semif_remote_url(root: &Path) -> String {
    if let Ok(s) = std::env::var("ERESHKIGAL_REMOTE_URL") {
        let t = s.trim();
        if !t.is_empty() {
            return t.trim_end_matches('/').to_string();
        }
    }
    semif_str(root, "remote_url")
        .map(|s| s.trim().trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "http://10.55.0.2:8786".into())
}

/// Optional DiffusionGemma / `djev-run` peer lane URL (`semif.peer_lanes.djev_url`
/// or `ERESHKIGAL_DJEV_URL`). Empty means the lane is off.
pub fn semif_peer_djev_url(root: &Path) -> Option<String> {
    if let Ok(s) = std::env::var("ERESHKIGAL_DJEV_URL") {
        let t = s.trim().trim_end_matches('/').to_string();
        if !t.is_empty() {
            return Some(t);
        }
    }
    load_config(root)
        .and_then(|cfg| {
            cfg.get("semif")
                .and_then(|m| m.get("peer_lanes"))
                .and_then(|p| p.get("djev_url"))
                .and_then(Value::as_str)
                .map(|s| s.trim().trim_end_matches('/').to_string())
        })
        .filter(|s| !s.is_empty())
}

/// Optional mmproj GGUF for vision logits (`semif.mmproj` or `ERESHKIGAL_MMPROJ`).
#[allow(dead_code)] // Wired when OCT / vision SemIf path is enabled (default-off).
pub fn semif_mmproj_path(root: &Path) -> Option<PathBuf> {
    if let Ok(p) = std::env::var("ERESHKIGAL_MMPROJ") {
        if !p.trim().is_empty() {
            return Some(resolve_semif_path(root, p.trim()));
        }
    }
    semif_str(root, "mmproj").map(|p| resolve_semif_path(root, &p))
}

/// When true, `decree` decide/run/test still spawn `ereshkigal serve --stdio`.
/// Default false — Wordkeep's shared resolved scorer handles decide.
pub fn semif_decree_subprocess(root: &Path) -> bool {
    if let Ok(s) = std::env::var("WORDKEEP_DECREE_SUBPROCESS") {
        let t = s.trim();
        if matches!(t, "1" | "true" | "yes" | "on") {
            return true;
        }
        if matches!(t, "0" | "false" | "no" | "off") {
            return false;
        }
    }
    load_config(root)
        .and_then(|cfg| {
            cfg.get("semif")
                .and_then(|m| m.get("decree_subprocess"))
                .and_then(Value::as_bool)
        })
        .unwrap_or(false)
}

/// SemIf scorer backend name. Unknown names fall back in `semif::resolve_scorer`.
/// `WORDKEEP_SEMIF_BACKEND` / `ERESHKIGAL_BACKEND` override config (mcp.sh uses this to
/// keep a second Cursor MCP off Vulkan GGUF entirely).
pub fn semif_backend(root: &Path) -> String {
    for key in ["WORDKEEP_SEMIF_BACKEND", "ERESHKIGAL_BACKEND"] {
        if let Ok(s) = std::env::var(key) {
            let t = s.trim();
            if !t.is_empty() {
                return t.to_string();
            }
        }
    }
    load_config(root)
        .and_then(|cfg| {
            cfg.get("semif")
                .and_then(|m| m.get("backend"))
                .and_then(Value::as_str)
                .map(|s| s.to_string())
        })
        .unwrap_or_else(default_semif_backend)
}

fn semif_str(root: &Path, key: &str) -> Option<String> {
    load_config(root).and_then(|cfg| {
        cfg.get("semif")
            .and_then(|m| m.get(key))
            .and_then(Value::as_str)
            .map(|s| s.to_string())
    })
}

/// Serving mode: `direct` | `serial` | `shared`.
pub fn semif_mode(root: &Path) -> String {
    semif_str(root, "mode").unwrap_or_else(|| "shared".into())
}

/// Debias: `none` | `permute` | `pride` | `adaptive`.
pub fn semif_debias(root: &Path) -> String {
    semif_str(root, "debias").unwrap_or_else(|| "adaptive".into())
}

/// Vulkan draft + CPU escalate when conformal will not commit.
/// Default true when built with `ereshkigal-vulkan`; ignored without GGUF feature.
pub fn semif_tandem(root: &Path) -> bool {
    load_config(root)
        .and_then(|cfg| {
            cfg.get("semif")
                .and_then(|m| m.get("tandem"))
                .and_then(Value::as_bool)
        })
        .unwrap_or_else(|| cfg!(feature = "ereshkigal-vulkan"))
}

/// Adaptive debias: conformal qhat used to decide whether extra permute cycles run.
pub fn semif_adaptive_qhat(root: &Path) -> f64 {
    load_config(root)
        .and_then(|cfg| {
            cfg.get("semif")
                .and_then(|m| m.get("adaptive"))
                .and_then(|a| a.get("qhat"))
                .and_then(Value::as_f64)
        })
        .unwrap_or_else(|| semif_cascade_qhat(root))
}

/// Adaptive debias: skip permute cycles when top1−top2 ≥ this margin.
pub fn semif_adaptive_margin_min(root: &Path) -> f64 {
    load_config(root)
        .and_then(|cfg| {
            cfg.get("semif")
                .and_then(|m| m.get("adaptive"))
                .and_then(|a| a.get("margin_min"))
                .and_then(Value::as_f64)
        })
        .unwrap_or(0.15)
}

/// Draft GGUF path (`semif.gguf` or `ERESHKIGAL_GGUF`).
pub fn semif_gguf_path(root: &Path) -> Option<PathBuf> {
    if let Ok(p) = std::env::var("ERESHKIGAL_GGUF") {
        if !p.trim().is_empty() {
            return Some(resolve_semif_path(root, p.trim()));
        }
    }
    semif_str(root, "gguf").map(|p| resolve_semif_path(root, &p))
}

/// Verify GGUF path for conformal cascade.
pub fn semif_gguf_verify_path(root: &Path) -> Option<PathBuf> {
    if let Ok(p) = std::env::var("ERESHKIGAL_GGUF_VERIFY") {
        if !p.trim().is_empty() {
            return Some(resolve_semif_path(root, p.trim()));
        }
    }
    semif_str(root, "gguf_verify").map(|p| resolve_semif_path(root, &p))
}

/// Optional LoRA adapter GGUF for the draft student (`semif.adapter` or `ERESHKIGAL_ADAPTER`).
/// Applied to draft (+ tandem CPU draft) only — never to `gguf_verify`.
pub fn semif_adapter_path(root: &Path) -> Option<PathBuf> {
    if let Ok(p) = std::env::var("ERESHKIGAL_ADAPTER") {
        if !p.trim().is_empty() {
            return Some(resolve_semif_path(root, p.trim()));
        }
    }
    semif_str(root, "adapter").map(|p| resolve_semif_path(root, &p))
}

/// LoRA adapter scale (`ERESHKIGAL_ADAPTER_SCALE` then `semif.adapter_scale`, default 1.0).
pub fn semif_adapter_scale(root: &Path) -> f32 {
    if let Ok(s) = std::env::var("ERESHKIGAL_ADAPTER_SCALE") {
        if let Ok(v) = s.trim().parse::<f32>() {
            if v.is_finite() && v > 0.0 {
                return v;
            }
        }
    }
    load_config(root)
        .and_then(|cfg| {
            cfg.get("semif")
                .and_then(|m| m.get("adapter_scale"))
                .and_then(|v| v.as_f64())
                .map(|f| f as f32)
        })
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(1.0)
}

/// Post-hoc temperature for calibrated probabilities (`semif.temperature`, default 1.0).
/// Argmax-invariant; set via grouped OOF fit.
/// Per-type temperatures from `semif.calibration` JSON (`T_choice`/`T_noul`/`T_score`).
pub fn semif_type_temperatures(root: &Path) -> ereshkigal_lang::TypeTemperatures {
    load_config(root)
        .and_then(|cfg| cfg.get("semif").and_then(|m| m.get("calibration")).cloned())
        .map(|v| ereshkigal_lang::TypeTemperatures::from_json(&v))
        .unwrap_or_default()
}

pub fn semif_temperature(root: &Path) -> f64 {
    if let Ok(s) = std::env::var("ERESHKIGAL_TEMPERATURE") {
        if let Ok(v) = s.trim().parse::<f64>() {
            if v.is_finite() && v > 0.0 {
                return v;
            }
        }
    }
    load_config(root)
        .and_then(|cfg| {
            cfg.get("semif")
                .and_then(|m| m.get("temperature"))
                .and_then(|v| v.as_f64())
        })
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(1.0)
}

#[cfg(any(test, feature = "ereshkigal"))]
pub fn semif_tokenizer_source(root: &Path) -> String {
    semif_str(root, "tokenizer_source").unwrap_or_else(|| "Qwen/Qwen3-0.6B".into())
}

#[cfg(any(test, feature = "ereshkigal"))]
pub fn semif_tokenizer_revision(root: &Path) -> String {
    semif_str(root, "tokenizer_revision")
        .unwrap_or_else(|| "c1899de289a04d12100db370d81485cdf75e47ca".into())
}

pub fn semif_n_gpu_layers(root: &Path) -> u32 {
    // Launcher (`mcp.sh`) forces `0` when another MCP already holds the SemIf GPU lease.
    if let Ok(s) = std::env::var("ERESHKIGAL_N_GPU_LAYERS") {
        if let Ok(v) = s.trim().parse::<u32>() {
            return v;
        }
    }
    load_config(root)
        .and_then(|cfg| {
            cfg.get("semif")
                .and_then(|m| m.get("n_gpu_layers"))
                .and_then(Value::as_u64)
        })
        .unwrap_or(99) as u32
}

#[cfg(any(test, feature = "ereshkigal"))]
pub fn semif_threads(root: &Path) -> i32 {
    load_config(root)
        .and_then(|cfg| {
            cfg.get("semif")
                .and_then(|m| m.get("threads"))
                .and_then(Value::as_u64)
        })
        .map(|n| n as i32)
        .unwrap_or(0)
}

pub fn semif_cascade_routing(root: &Path) -> String {
    load_config(root)
        .and_then(|cfg| {
            cfg.get("semif")
                .and_then(|m| m.get("cascade"))
                .and_then(|c| c.get("routing"))
                .and_then(Value::as_str)
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| "conformal".into())
}

pub fn semif_cascade_qhat(root: &Path) -> f64 {
    load_config(root)
        .and_then(|cfg| {
            cfg.get("semif")
                .and_then(|m| m.get("cascade"))
                .and_then(|c| c.get("qhat"))
                .and_then(Value::as_f64)
        })
        .unwrap_or(0.1)
}

pub fn semif_knowledge_cascade(root: &Path) -> bool {
    load_config(root)
        .and_then(|cfg| {
            cfg.get("semif")
                .and_then(|m| m.get("knowledge_cascade"))
                .and_then(Value::as_bool)
        })
        .unwrap_or(false)
}

/// Debias for `knowledge_search semif:true`. Default `none` (one forward).
/// Decide still uses [`semif_debias`]. Set `knowledge_debias: permute` to match decide.
pub fn semif_knowledge_debias(root: &Path) -> String {
    semif_str(root, "knowledge_debias").unwrap_or_else(|| "none".into())
}

/// llama.cpp sequences. Wordkeep scores `direct` one seq at a time; `n_seq_max>1`
/// shrinks per-seq KV on some backends and caused `NoKvCacheSlot` on knowledge heads.
/// Production pin is **8** (knowledge head=5 + margin); larger batches serial-fall-back
/// in ereshkigal `score_shared`. Benches may still pass `N_SEQ_MAX=32`.
pub fn semif_n_seq_max(root: &Path) -> u32 {
    if let Ok(s) = std::env::var("ERESHKIGAL_N_SEQ_MAX") {
        if let Ok(v) = s.trim().parse::<u64>() {
            return v.clamp(1, 64) as u32;
        }
    }
    load_config(root)
        .and_then(|cfg| {
            cfg.get("semif")
                .and_then(|m| m.get("n_seq_max"))
                .and_then(Value::as_u64)
        })
        .map(|n| n.clamp(1, 64) as u32)
        .unwrap_or(1)
}

/// Max prompt tokens for the draft context (`semif.max_prompt_tokens`, default 1024).
/// ereshkigal-core pads +64 for n_ctx. Escalate engines (CPU draft / verify) use the same.
#[cfg(any(test, feature = "ereshkigal"))]
pub fn semif_max_prompt_tokens(root: &Path) -> usize {
    if let Ok(s) = std::env::var("ERESHKIGAL_MAX_PROMPT_TOKENS") {
        if let Ok(v) = s.trim().parse::<usize>() {
            if v >= 256 {
                return v.min(8192);
            }
        }
    }
    load_config(root)
        .and_then(|cfg| {
            cfg.get("semif")
                .and_then(|m| m.get("max_prompt_tokens"))
                .and_then(Value::as_u64)
        })
        .map(|n| (n as usize).clamp(256, 8192))
        .unwrap_or(1024)
}

pub fn semif_decrees_path(root: &Path) -> Option<PathBuf> {
    if let Some(p) = semif_str(root, "decrees") {
        return Some(resolve_semif_path(root, &p));
    }
    let candidates = [
        root.join("tools/ereshkigal/decrees"),
        root.join("decrees"),
    ];
    candidates.into_iter().find(|p| p.is_dir())
}

/// Optional path to the `ereshkigal` language CLI for the resident serve bridge.
pub fn semif_serve_bin(root: &Path) -> Option<PathBuf> {
    if let Ok(p) = std::env::var("ERESHKIGAL_BIN") {
        if !p.trim().is_empty() {
            return Some(PathBuf::from(p.trim()));
        }
    }
    if let Some(p) = semif_str(root, "serve_bin") {
        return Some(resolve_semif_path(root, &p));
    }
    // Prefer Vulkan CLI when Wordkeep itself is Vulkan-linked.
    #[cfg(feature = "ereshkigal-vulkan")]
    {
        let vk = root.join("tools/ereshkigal/target-vulkan/release/ereshkigal");
        if vk.is_file() {
            return Some(vk);
        }
    }
    let rel = root.join("tools/ereshkigal/target/release/ereshkigal");
    if rel.is_file() {
        return Some(rel);
    }
    let dbg = root.join("tools/ereshkigal/target/debug/ereshkigal");
    if dbg.is_file() {
        return Some(dbg);
    }
    None
}

fn resolve_semif_path(root: &Path, p: &str) -> PathBuf {
    let path = PathBuf::from(p);
    if path.is_absolute() {
        path
    } else {
        root.join(path)
    }
}

fn izakaya_u64(root: &Path, key: &str, default: u64) -> u64 {
    load_config(root)
        .and_then(|cfg| {
            cfg.get("izakaya")
                .and_then(|m| m.get(key))
                .and_then(Value::as_u64)
        })
        .unwrap_or(default)
}

/// Active-agent lease seconds (default 300). `WORDKEEP_IZAKAYA_TTL_SECS` overrides for tests.
pub fn izakaya_ttl_secs(root: &Path) -> u64 {
    std::env::var("WORDKEEP_IZAKAYA_TTL_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| izakaya_u64(root, "ttl_secs", 300))
}

/// Suspended-agent lease seconds (default 86400).
pub fn izakaya_suspend_ttl_secs(root: &Path) -> u64 {
    std::env::var("WORDKEEP_IZAKAYA_SUSPEND_TTL_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| izakaya_u64(root, "suspend_ttl_secs", 86_400))
}

/// Age after which an unaccepted handoff from a checked-out agent is orphaned.
pub fn izakaya_orphan_secs(root: &Path) -> u64 {
    std::env::var("WORDKEEP_IZAKAYA_ORPHAN_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| izakaya_u64(root, "orphan_secs", 86_400))
}

/// Age after which accepted/orphaned handoffs are dropped from the board. Default 7 days.
pub fn izakaya_handoff_retain_secs(root: &Path) -> u64 {
    std::env::var("WORDKEEP_IZAKAYA_HANDOFF_RETAIN_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| izakaya_u64(root, "handoff_retain_secs", 604_800))
}

/// Repo-relative directory of declarative discovery profiles.
pub fn izakaya_profiles_dir(root: &Path) -> String {
    load_config(root)
        .and_then(|cfg| {
            cfg.get("izakaya")
                .and_then(|m| m.get("profiles_dir"))
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_else(|| ".wordkeep/izakaya/profiles".to_string())
}

/// Like [`paths_from_args`], but uses `fallback` when `paths` is omitted or empty.
pub fn paths_from_args_or(
    _root: &Path,
    args: &Value,
    fallback: &[&str],
) -> Result<Vec<String>, String> {
    if let Some(arr) = args.get("paths").and_then(Value::as_array) {
        let raw: Vec<String> = arr
            .iter()
            .filter_map(|x| x.as_str().map(String::from))
            .collect();
        if !raw.is_empty() {
            return normalize_search_paths(&raw);
        }
    }
    Ok(fallback.iter().map(|s| s.to_string()).collect())
}

/// Subdirs to search when a tool's `paths` argument is omitted.
/// Reads `default_paths` from `<root>/.wordkeep/config.json`; falls back to `["src"]`.
pub fn default_paths(root: &Path) -> Vec<String> {
    let Some(v) = load_config(root) else {
        return fallback();
    };
    let Some(arr) = v.get("default_paths").and_then(Value::as_array) else {
        return fallback();
    };
    let paths: Vec<String> = arr
        .iter()
        .filter_map(|x| x.as_str().map(String::from))
        .collect();
    if paths.is_empty() {
        fallback()
    } else {
        paths
    }
}

fn fallback() -> Vec<String> {
    vec!["src".to_string()]
}

fn read_config_string(root: &Path, key: &str) -> Option<String> {
    load_config(root)?
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

/// Optional test-runner prefix from `.wordkeep/config.json` `test_command`.
pub fn test_filter_hint(root: &Path, tag: &str) -> String {
    let filter = if tag.starts_with('[') {
        tag.to_string()
    } else {
        format!("[{tag}]")
    };
    match read_config_string(root, "test_command") {
        Some(cmd) => format!("{cmd} \"{filter}\""),
        None => format!("your test runner, filter \"{filter}\""),
    }
}

/// Error text when a symbol-name tool is called without `symbol`.
pub fn symbol_required_err() -> String {
    "symbol is required (function/type/method NAME, not a file path). \
     For file:line navigation use outline; for nearby code use symbol_refs with kind:ref."
        .into()
}

/// Resolve a user-supplied file path against the workspace root and search paths.
/// Accepts repo-relative paths (`pkg/lib/Foo.cs`) or a unique basename
/// (`ModelLoader.cs`) searched under configured roots / profiles.
/// Convenience wrapper around [`resolve_file_with_args`] with empty args.
/// Kept for callers/tests that do not need profile/paths overrides.
#[allow(dead_code)]
pub fn resolve_file(root: &Path, file: &str) -> Result<PathBuf, String> {
    resolve_file_with_args(root, file, &serde_json::json!({}))
}

/// Like [`resolve_file`], honoring optional `profile` / `paths` in `args`.
pub fn resolve_file_with_args(root: &Path, file: &str, args: &Value) -> Result<PathBuf, String> {
    let rel = validate_rel_path(file)?;

    let direct = root.join(&rel);
    if direct.is_file() {
        return Ok(direct);
    }

    let search = paths_from_args(root, args).unwrap_or_else(|_| default_paths(root));
    for base in &search {
        let p = root.join(base).join(&rel);
        if p.is_file() {
            return Ok(p);
        }
    }

    if !rel.contains('/') {
        let prune = walk::prune_set(root);
        let mut matches = basename_matches(root, &rel, &prune, search.clone());
        if matches.is_empty() {
            matches = basename_matches(root, &rel, &prune, vec!["".to_string()]);
        }
        return match matches.len() {
            0 => {
                let profiles = list_profile_names(root);
                let hint = if profiles.is_empty() {
                    String::new()
                } else {
                    format!("; try profile: {:?} or broaden paths", profiles.join(", "))
                };
                Err(format!(
                    "cannot read {rel} (not under root or search paths{hint})"
                ))
            }
            1 => Ok(matches.remove(0)),
            n => Err(format!(
                "ambiguous file {rel} ({n} matches); pass a repo-relative path"
            )),
        };
    }

    Err(format!("cannot read {rel}"))
}

/// Names of configured path profiles (sorted).
pub fn list_profile_names(root: &Path) -> Vec<String> {
    let Some(cfg) = load_config(root) else {
        return Vec::new();
    };
    let Some(obj) = cfg.get("path_profiles").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut names: Vec<String> = obj.keys().cloned().collect();
    names.sort();
    names
}

/// Collect paths whose basename equals `name`, searching each `bases` entry under `root`.
/// Pass `bases: [""]` to walk the whole repo (still pruned). Results are deduped.
pub fn basename_matches(
    root: &Path,
    name: &str,
    prune: &HashSet<String>,
    bases: Vec<String>,
) -> Vec<PathBuf> {
    let mut matches = Vec::new();
    for base in bases {
        let start = if base.is_empty() {
            root.to_path_buf()
        } else {
            root.join(&base)
        };
        if !start.is_dir() {
            continue;
        }
        for path in walk::files(&start, prune) {
            if path.file_name().map(|n| n.to_string_lossy() == name).unwrap_or(false) {
                if !matches.contains(&path) {
                    matches.push(path);
                }
            }
        }
    }
    matches
}

/// Repo-relative path string for display (forward slashes).
pub fn rel_path(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Appended to symbol_context not-found lines.
pub fn symbol_not_found_hint(paths: &[String]) -> String {
    format!(
        "Hint: broaden with paths:[...] or profile, or profile_upsert to add a missing tree \
         (currently searching {paths:?}); names match on the trailing :: segment."
    )
}

/// Hint when a zero-result query might be outside the active profile coverage.
#[allow(dead_code)]
pub fn coverage_hint(root: &Path, paths: &[String]) -> String {
    let profiles = list_profile_names(root);
    if profiles.is_empty() {
        return format!(
            "Hint: zero results under {paths:?}; broaden paths, call profile_upsert, \
             or check index_stale after a large diff."
        );
    }
    format!(
        "Hint: zero results under {paths:?}; try profile one of {:?} or broaden paths; \
         use profile_upsert to persist a new tree; check index_stale after a large diff.",
        profiles
    )
}

/// Card kinds rendered by the wiki telemetry dashboard (provider-generic).
#[allow(dead_code)] // Parsed for wiki Providers board; bin may not call yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TelemetryCardKind {
    Metric,
    Sparkline,
    Donut,
    Bar,
    Activity,
}

#[allow(dead_code)]
impl TelemetryCardKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Metric => "metric",
            Self::Sparkline => "sparkline",
            Self::Donut => "donut",
            Self::Bar => "bar",
            Self::Activity => "activity",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "metric" => Some(Self::Metric),
            "sparkline" => Some(Self::Sparkline),
            "donut" => Some(Self::Donut),
            "bar" => Some(Self::Bar),
            "activity" => Some(Self::Activity),
            _ => None,
        }
    }
}

/// One chart/metric card declared under a telemetry provider.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelemetryCardSpec {
    pub kind: TelemetryCardKind,
    pub title: String,
    /// JSON Pointer (RFC 6901 subset: `/a/b`) into the sidecar document for the primary value.
    pub value: Option<String>,
    /// JSON Pointer for a secondary detail string (metric cards).
    pub detail: Option<String>,
    /// JSON Pointer for series data (sparkline / donut / bar / activity).
    pub series: Option<String>,
}

/// Config-declared telemetry sidecar provider (fabric-agnostic).
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelemetryProviderSpec {
    pub name: String,
    /// Repo-relative path to the JSON sidecar written by an out-of-tree producer.
    pub sidecar: String,
    pub refresh_secs: u64,
    pub stale_secs: u64,
    pub cards: Vec<TelemetryCardSpec>,
}

#[allow(dead_code)]
const DEFAULT_PROVIDER_REFRESH_SECS: u64 = 30;
#[allow(dead_code)]
const DEFAULT_PROVIDER_STALE_MULT: u64 = 3;

/// Parse `telemetry_providers` from `.wordkeep/config.json` (empty when missing).
#[allow(dead_code)]
pub fn telemetry_providers(root: &Path) -> Result<Vec<TelemetryProviderSpec>, String> {
    let Some(cfg) = load_config(root) else {
        return Ok(Vec::new());
    };
    parse_telemetry_providers(&cfg)
}

/// Parse provider specs from an already-loaded config document.
#[allow(dead_code)]
pub fn parse_telemetry_providers(cfg: &Value) -> Result<Vec<TelemetryProviderSpec>, String> {
    let Some(arr) = cfg.get("telemetry_providers").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(arr.len());
    for (i, entry) in arr.iter().enumerate() {
        let name = entry
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("telemetry_providers[{i}].name must be a non-empty string"))?
            .to_string();
        let sidecar_raw = entry
            .get("sidecar")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("telemetry_providers[{i}].sidecar must be a non-empty string"))?;
        let sidecar = validate_rel_path(sidecar_raw)
            .map_err(|e| format!("telemetry_providers[{i}].sidecar: {e}"))?;
        let refresh_secs = entry
            .get("refresh_secs")
            .and_then(Value::as_u64)
            .unwrap_or(DEFAULT_PROVIDER_REFRESH_SECS)
            .max(1);
        let stale_secs = entry
            .get("stale_secs")
            .and_then(Value::as_u64)
            .unwrap_or(refresh_secs.saturating_mul(DEFAULT_PROVIDER_STALE_MULT))
            .max(refresh_secs);
        let cards_arr = entry
            .get("cards")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut cards = Vec::with_capacity(cards_arr.len());
        for (j, card) in cards_arr.iter().enumerate() {
            let kind_raw = card
                .get("kind")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("telemetry_providers[{i}].cards[{j}].kind required"))?;
            let kind = TelemetryCardKind::parse(kind_raw).ok_or_else(|| {
                format!(
                    "telemetry_providers[{i}].cards[{j}].kind unknown: {kind_raw} \
                     (expected metric|sparkline|donut|bar|activity)"
                )
            })?;
            let title = card
                .get("title")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    format!("telemetry_providers[{i}].cards[{j}].title must be a non-empty string")
                })?
                .to_string();
            let value = card
                .get("value")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let detail = card
                .get("detail")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let series = card
                .get("series")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            match kind {
                TelemetryCardKind::Metric => {
                    if value.is_none() {
                        return Err(format!(
                            "telemetry_providers[{i}].cards[{j}] metric requires value pointer"
                        ));
                    }
                }
                TelemetryCardKind::Sparkline
                | TelemetryCardKind::Donut
                | TelemetryCardKind::Bar
                | TelemetryCardKind::Activity => {
                    if series.is_none() {
                        return Err(format!(
                            "telemetry_providers[{i}].cards[{j}] {} requires series pointer",
                            kind.as_str()
                        ));
                    }
                }
            }
            cards.push(TelemetryCardSpec {
                kind,
                title,
                value,
                detail,
                series,
            });
        }
        out.push(TelemetryProviderSpec {
            name,
            sidecar,
            refresh_secs,
            stale_secs,
            cards,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("wk_cfg_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".wordkeep")).unwrap();
        dir
    }

    #[test]
    fn missing_config_falls_back_to_src() {
        let dir = std::env::temp_dir().join(format!("wk_cfg_missing_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(default_paths(&dir), vec!["src".to_string()]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn semif_defaults_and_overrides() {
        let _guard = crate::cache::test_env_lock();
        let dir = tmp("semif");
        // Parallel cargo tests may leak WORDKEEP_SEMIF_BACKEND / ERESHKIGAL_BACKEND.
        std::env::remove_var("WORDKEEP_SEMIF_BACKEND");
        std::env::remove_var("ERESHKIGAL_BACKEND");
        std::env::remove_var("ERESHKIGAL_ADAPTER_SCALE");
        std::env::remove_var("ERESHKIGAL_TEMPERATURE");
        std::env::remove_var("ERESHKIGAL_N_SEQ_MAX");
        assert!(semif_enabled(&dir));
        assert_eq!(semif_backend(&dir), default_semif_backend());
        assert_eq!(semif_knowledge_debias(&dir), "none");
        assert_eq!(semif_debias(&dir), "adaptive");
        assert!((semif_adaptive_margin_min(&dir) - 0.15).abs() < 1e-9);
        assert_eq!(semif_n_seq_max(&dir), 1);
        assert!((semif_adapter_scale(&dir) - 1.0).abs() < 1e-6);
        assert!((semif_temperature(&dir) - 1.0).abs() < 1e-12);
        assert_eq!(semif_tandem(&dir), cfg!(feature = "ereshkigal-vulkan"));
        fs::write(
            dir.join(".wordkeep/config.json"),
            r#"{"semif":{"enabled":false,"backend":"torch","debias":"permute","tandem":false,"adapter_scale":1.5,"temperature":0.8,"adaptive":{"qhat":0.2,"margin_min":0.25}}}"#,
        )
        .unwrap();
        assert!(!semif_enabled(&dir));
        assert_eq!(semif_backend(&dir), "torch");
        assert_eq!(semif_debias(&dir), "permute");
        assert!(!semif_tandem(&dir));
        assert!((semif_adaptive_qhat(&dir) - 0.2).abs() < 1e-9);
        assert!((semif_adaptive_margin_min(&dir) - 0.25).abs() < 1e-9);
        assert!((semif_adapter_scale(&dir) - 1.5).abs() < 1e-6);
        assert!((semif_temperature(&dir) - 0.8).abs() < 1e-12);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn semif_n_seq_max_allows_shared_wavefront_size() {
        let _guard = crate::cache::test_env_lock();
        let dir = tmp("n_seq");
        std::env::remove_var("ERESHKIGAL_N_SEQ_MAX");
        fs::write(
            dir.join(".wordkeep/config.json"),
            r#"{"semif":{"n_seq_max":32}}"#,
        )
        .unwrap();
        assert_eq!(semif_n_seq_max(&dir), 32);
        fs::write(
            dir.join(".wordkeep/config.json"),
            r#"{"semif":{"n_seq_max":99}}"#,
        )
        .unwrap();
        assert_eq!(semif_n_seq_max(&dir), 64); // clamp ceiling
        std::env::set_var("ERESHKIGAL_N_SEQ_MAX", "8");
        assert_eq!(semif_n_seq_max(&dir), 8);
        std::env::remove_var("ERESHKIGAL_N_SEQ_MAX");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn semif_max_prompt_tokens_defaults_and_overrides() {
        let _guard = crate::cache::test_env_lock();
        let dir = tmp("max_prompt");
        std::env::remove_var("ERESHKIGAL_MAX_PROMPT_TOKENS");
        assert_eq!(semif_max_prompt_tokens(&dir), 1024);
        fs::write(
            dir.join(".wordkeep/config.json"),
            r#"{"semif":{"max_prompt_tokens":2048}}"#,
        )
        .unwrap();
        assert_eq!(semif_max_prompt_tokens(&dir), 2048);
        std::env::set_var("ERESHKIGAL_MAX_PROMPT_TOKENS", "512");
        assert_eq!(semif_max_prompt_tokens(&dir), 512);
        std::env::remove_var("ERESHKIGAL_MAX_PROMPT_TOKENS");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn semif_adapter_scale_env_overrides_config() {
        let _guard = crate::cache::test_env_lock();
        let dir = tmp("adapter_scale_env");
        fs::write(
            dir.join(".wordkeep/config.json"),
            r#"{"semif":{"adapter_scale":1.25}}"#,
        )
        .unwrap();
        // SAFETY: test-only env mutation; serial under cargo's default test harness for this module.
        std::env::set_var("ERESHKIGAL_ADAPTER_SCALE", "0.75");
        assert!((semif_adapter_scale(&dir) - 0.75).abs() < 1e-6);
        std::env::remove_var("ERESHKIGAL_ADAPTER_SCALE");
        assert!((semif_adapter_scale(&dir) - 1.25).abs() < 1e-6);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn semif_n_gpu_layers_env_overrides_config() {
        let _guard = crate::cache::test_env_lock();
        let dir = tmp("n_gpu_env");
        fs::write(
            dir.join(".wordkeep/config.json"),
            r#"{"semif":{"n_gpu_layers":99}}"#,
        )
        .unwrap();
        // SAFETY: test-only env mutation; serial under cargo's default test harness for this module.
        std::env::set_var("ERESHKIGAL_N_GPU_LAYERS", "0");
        assert_eq!(semif_n_gpu_layers(&dir), 0);
        std::env::remove_var("ERESHKIGAL_N_GPU_LAYERS");
        assert_eq!(semif_n_gpu_layers(&dir), 99);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn semif_backend_env_overrides_config() {
        let _guard = crate::cache::test_env_lock();
        let dir = tmp("backend_env");
        fs::write(
            dir.join(".wordkeep/config.json"),
            r#"{"semif":{"backend":"ereshkigal"}}"#,
        )
        .unwrap();
        // SAFETY: test-only env mutation; serial under cargo's default test harness for this module.
        std::env::remove_var("ERESHKIGAL_BACKEND");
        std::env::set_var("WORDKEEP_SEMIF_BACKEND", "heuristic");
        assert_eq!(semif_backend(&dir), "heuristic");
        std::env::remove_var("WORDKEEP_SEMIF_BACKEND");
        assert_eq!(semif_backend(&dir), "ereshkigal");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_default_paths_from_config() {
        let dir = tmp("ok");
        fs::write(
            dir.join(".wordkeep/config.json"),
            r#"{"default_paths":["src","pkg/lib"]}"#,
        )
        .unwrap();
        assert_eq!(
            default_paths(&dir),
            vec!["src".to_string(), "pkg/lib".to_string()]
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn profile_precedence_explicit_paths_win() {
        let dir = tmp("prof");
        fs::write(
            dir.join(".wordkeep/config.json"),
            r#"{
              "default_paths":["src"],
              "default_profile":"engine",
              "path_profiles":{"engine":["src"],"kkbp":["tools/kkbp"]},
              "profile_hints":{"kkbp":["kkbp","ghilli"]}
            }"#,
        )
        .unwrap();
        let args = serde_json::json!({"paths":["docs"], "profile":"kkbp"});
        assert_eq!(
            paths_from_args(&dir, &args).unwrap(),
            vec!["docs".to_string()]
        );
        let args = serde_json::json!({"profile":"kkbp"});
        assert_eq!(
            paths_from_args(&dir, &args).unwrap(),
            vec!["tools/kkbp".to_string()]
        );
        let args = serde_json::json!({});
        assert_eq!(
            paths_from_args_with_hint(&dir, &args, Some("fix ghilli cloak")).unwrap(),
            vec!["tools/kkbp".to_string()]
        );
        let args = serde_json::json!({});
        assert_eq!(
            paths_from_args(&dir, &args).unwrap(),
            vec!["src".to_string()]
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_file_finds_by_basename_under_default_paths() {
        let dir = tmp("resolve");
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(
            dir.join(".wordkeep/config.json"),
            r#"{"default_paths":["src"]}"#,
        )
        .unwrap();
        fs::write(dir.join("src/Foo.rs"), "fn main() {}\n").unwrap();
        let p = resolve_file(&dir, "Foo.rs").unwrap();
        assert_eq!(p, dir.join("src/Foo.rs"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_file_falls_back_to_whole_repo_for_basename() {
        let dir = tmp("resolve_repo");
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::create_dir_all(dir.join("pkg/lib")).unwrap();
        fs::write(
            dir.join(".wordkeep/config.json"),
            r#"{"default_paths":["src"]}"#,
        )
        .unwrap();
        fs::write(dir.join("pkg/lib/stats.rs"), "fn main() {}\n").unwrap();
        let p = resolve_file(&dir, "stats.rs").unwrap();
        assert_eq!(p, dir.join("pkg/lib/stats.rs"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn validate_rel_path_rejects_traversal_and_absolute() {
        assert!(validate_rel_path("../etc/passwd").is_err());
        assert!(validate_rel_path("/etc/passwd").is_err());
        assert!(validate_rel_path("C:/Windows/System32").is_err());
        assert_eq!(validate_rel_path("src/foo.rs").unwrap(), "src/foo.rs");
    }

    #[test]
    fn paths_from_args_rejects_escape() {
        let dir = tmp("escape");
        let args = serde_json::json!({ "paths": ["../outside"] });
        assert!(paths_from_args(&dir, &args).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_filter_hint_uses_config_or_fallback() {
        let dir = tmp("test_cmd");
        // empty config still exists from tmp(); remove it for fallback case
        let _ = fs::remove_file(dir.join(".wordkeep/config.json"));
        assert_eq!(
            test_filter_hint(&dir, "unit"),
            "your test runner, filter \"[unit]\""
        );
        fs::write(
            dir.join(".wordkeep/config.json"),
            r#"{"test_command":"ctest -R"}"#,
        )
        .unwrap();
        assert_eq!(test_filter_hint(&dir, "unit"), "ctest -R \"[unit]\"");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn semif_adapter_env_overrides_config() {
        let dir = tmp("adapter_env");
        fs::write(
            dir.join(".wordkeep/config.json"),
            r#"{"semif":{"adapter":".wordkeep/models/from-config.gguf"}}"#,
        )
        .unwrap();
        // Clear env so config is visible, then override.
        std::env::remove_var("ERESHKIGAL_ADAPTER");
        let from_cfg = semif_adapter_path(&dir).expect("config adapter");
        assert!(from_cfg.ends_with("from-config.gguf"));
        std::env::set_var("ERESHKIGAL_ADAPTER", ".wordkeep/models/from-env.gguf");
        let from_env = semif_adapter_path(&dir).expect("env adapter");
        assert!(from_env.ends_with("from-env.gguf"));
        std::env::remove_var("ERESHKIGAL_ADAPTER");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn commit_ignore_defaults_and_override() {
        let dir = tmp("cignore");
        let _ = fs::remove_file(dir.join(".wordkeep/config.json"));
        let defaults = commit_ignore(&dir);
        assert!(defaults.iter().any(|p| p.starts_with(".cache")));
        assert!(defaults.iter().any(|p| p.starts_with("target")));
        assert!(defaults.iter().any(|p| p.starts_with("node_modules")));

        fs::write(
            dir.join(".wordkeep/config.json"),
            r#"{"commit_ignore":["pacman-overlay/"]}"#,
        )
        .unwrap();
        let custom = commit_ignore(&dir);
        assert_eq!(custom, vec!["pacman-overlay/".to_string()]);

        fs::write(dir.join(".wordkeep/config.json"), r#"{"commit_ignore":[]}"#).unwrap();
        assert!(commit_ignore(&dir).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn telemetry_providers_empty_when_missing() {
        let dir = tmp("tp_empty");
        fs::write(dir.join(".wordkeep/config.json"), r#"{}"#).unwrap();
        assert!(telemetry_providers(&dir).unwrap().is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn telemetry_providers_parse_and_validate() {
        let dir = tmp("tp_ok");
        fs::write(
            dir.join(".wordkeep/config.json"),
            r#"{
              "telemetry_providers": [{
                "name": "Fabric",
                "sidecar": ".cache/palaestra/telemetry_provider.json",
                "refresh_secs": 30,
                "cards": [
                  {"kind": "metric", "title": "Peer", "value": "/presence", "detail": "/role"},
                  {"kind": "sparkline", "title": "RTT", "series": "/rtt_ms_history"},
                  {"kind": "donut", "title": "Backends", "series": "/semif_backends"},
                  {"kind": "bar", "title": "Lanes", "series": "/task_lanes"},
                  {"kind": "activity", "title": "Recent", "series": "/recent_activity"}
                ]
              }]
            }"#,
        )
        .unwrap();
        let specs = telemetry_providers(&dir).unwrap();
        assert_eq!(specs.len(), 1);
        assert_eq!(specs[0].name, "Fabric");
        assert_eq!(specs[0].sidecar, ".cache/palaestra/telemetry_provider.json");
        assert_eq!(specs[0].refresh_secs, 30);
        assert_eq!(specs[0].stale_secs, 90);
        assert_eq!(specs[0].cards.len(), 5);
        assert_eq!(specs[0].cards[0].kind, TelemetryCardKind::Metric);
        assert_eq!(specs[0].cards[1].kind, TelemetryCardKind::Sparkline);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn telemetry_providers_reject_escape_and_bad_kind() {
        let bad_path = serde_json::json!({
            "telemetry_providers": [{
                "name": "X",
                "sidecar": "../outside.json",
                "cards": []
            }]
        });
        assert!(parse_telemetry_providers(&bad_path).unwrap_err().contains("sidecar"));

        let bad_kind = serde_json::json!({
            "telemetry_providers": [{
                "name": "X",
                "sidecar": ".cache/x.json",
                "cards": [{"kind": "heatmap", "title": "Nope", "series": "/a"}]
            }]
        });
        assert!(parse_telemetry_providers(&bad_kind).unwrap_err().contains("kind"));
    }
}
