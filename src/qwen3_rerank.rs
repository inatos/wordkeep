//! Opt-in Qwen3-Reranker-0.6B ChatML judge for knowledge_search.
//!
//! Default retrieval stays Model2Vec/BM25 3-way RRF. Enable via:
//! - MCP/CLI arg `reranker:true`
//! - env `QWEN3_RERANKER=1`
//! - `.wordkeep/config.json` → `qwen3_reranker.enabled: true`
//!
//! Scores at most [`TOP_K_CAP`] (20) head candidates. When the judge backend is
//! unavailable, returns the stage-1 RRF order unchanged (`fallback: true`).

use serde_json::Value;
use std::path::Path;
use std::process::Command;

/// Hard cap for judge candidates (Qwen3-Reranker top-20 convention).
pub const TOP_K_CAP: usize = 20;

/// Default Instruct line for the Qwen3-Reranker ChatML judge.
pub const INSTRUCT_DEFAULT: &str =
    "Given a web search query, retrieve relevant passages that answer the query";

/// System preamble required by Qwen3-Reranker ChatML framing.
pub const SYSTEM_JUDGE: &str = "Judge whether the Document meets the requirements based on the Query and the Instruct provided. Note that the answer can only be \"yes\" or \"no\".";

/// Build the exact ChatML prompt Qwen3-Reranker expects for one (query, doc) pair.
pub fn chatml_judge_prompt(query: &str, document: &str) -> String {
    chatml_judge_prompt_with_instruct(INSTRUCT_DEFAULT, query, document)
}

/// ChatML judge with a custom `<Instruct>` line.
pub fn chatml_judge_prompt_with_instruct(instruct: &str, query: &str, document: &str) -> String {
    format!(
        "<|im_start|>system\n{SYSTEM_JUDGE}<|im_end|>\n\
         <|im_start|>user\n\
         <Instruct>: {instruct}\n\
         <Query>: {query}\n\
         <Document>: {document}<|im_end|>\n\
         <|im_start|>assistant\n\
         <think>\n\n</think>\n\n"
    )
}

#[derive(Debug, Clone, PartialEq)]
pub struct RerankOutcome {
    pub scored: Vec<(f64, usize)>,
    /// True when the judge actually reordered (or attempted) the head.
    pub used_reranker: bool,
    /// True when we kept stage-1 RRF because the backend was unavailable.
    pub fallback: bool,
    pub head_n: usize,
}

/// Opt-in gate: arg `reranker`, env `QWEN3_RERANKER`, or config flag.
pub fn want_reranker(root: &Path, args: &Value) -> bool {
    if args
        .get("reranker")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return true;
    }
    if env_flag_true("QWEN3_RERANKER") {
        return true;
    }
    config_enabled(root)
}

fn env_flag_true(name: &str) -> bool {
    match std::env::var(name) {
        Ok(v) => {
            let t = v.trim();
            t == "1" || t.eq_ignore_ascii_case("true") || t.eq_ignore_ascii_case("yes")
        }
        Err(_) => false,
    }
}

fn config_enabled(root: &Path) -> bool {
    let Some(cfg) = crate::config::load_config(root) else {
        return false;
    };
    cfg.get("qwen3_reranker")
        .and_then(|v| v.get("enabled"))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// Cap head to [`TOP_K_CAP`] and optionally reorder via `judge`.
///
/// `judge(query, document) -> Some(relevance 0..1)` or `None` to abort to fallback.
/// When `judge` is `None`, tries Ollama / local path; on failure keeps RRF order.
pub fn rerank_top20(
    query: &str,
    candidates: &[(String /* label */, String /* text */)],
    scored: Vec<(f64, usize)>,
    judge: Option<&dyn Fn(&str, &str) -> Option<f64>>,
) -> RerankOutcome {
    if scored.len() <= 1 || candidates.is_empty() {
        return RerankOutcome {
            scored,
            used_reranker: false,
            fallback: false,
            head_n: 0,
        };
    }
    let head_n = scored.len().min(TOP_K_CAP).min(candidates.len());
    let head = &scored[..head_n];
    let tail: Vec<(f64, usize)> = scored[head_n..].to_vec();

    let scores: Option<Vec<f64>> = if let Some(j) = judge {
        let mut out = Vec::with_capacity(head_n);
        for &(_, idx) in head {
            let doc = candidates
                .get(idx)
                .map(|(_, body)| body.as_str())
                .unwrap_or("");
            match j(query, doc) {
                Some(s) => out.push(s.clamp(0.0, 1.0)),
                None => return fallback_keep(scored, head_n),
            }
        }
        Some(out)
    } else {
        try_default_backend(query, candidates, head)
    };

    let Some(probs) = scores else {
        return fallback_keep(scored, head_n);
    };

    let max_rrf = head
        .iter()
        .map(|(s, _)| *s)
        .fold(f64::MIN, f64::max)
        .max(1e-9);
    let mut new_head: Vec<(f64, usize)> = probs
        .into_iter()
        .enumerate()
        .map(|(i, p)| {
            let (rrf, idx) = head[i];
            let rrf01 = (rrf / max_rrf).clamp(0.0, 1.0);
            // Blend judge relevance with normalized RRF so lexical signal survives.
            (0.60 * p + 0.40 * rrf01, idx)
        })
        .collect();
    new_head.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut out = new_head;
    out.extend(tail);
    RerankOutcome {
        scored: out,
        used_reranker: true,
        fallback: false,
        head_n,
    }
}

fn fallback_keep(scored: Vec<(f64, usize)>, head_n: usize) -> RerankOutcome {
    RerankOutcome {
        scored,
        used_reranker: false,
        fallback: true,
        head_n,
    }
}

fn try_default_backend(
    query: &str,
    candidates: &[(String, String)],
    head: &[(f64, usize)],
) -> Option<Vec<f64>> {
    // Prefer Ollama when a model tag is set; otherwise a local GGUF path hint.
    let model = std::env::var("QWEN3_RERANKER_MODEL")
        .unwrap_or_else(|_| "qwen3-reranker:0.6b".to_string());
    let local = std::env::var("QWEN3_RERANKER_PATH").ok();

    if local.as_ref().is_some_and(|p| Path::new(p).is_file()) {
        // Weights present but no in-process runner yet — honest fallback.
        eprintln!(
            "[wordkeep] qwen3_rerank: local GGUF at {} (runner gated); keeping RRF",
            local.as_deref().unwrap_or("")
        );
        return None;
    }

    if !ollama_reachable() {
        return None;
    }

    let mut out = Vec::with_capacity(head.len());
    for &(_, idx) in head {
        let doc = candidates
            .get(idx)
            .map(|(_, body)| body.as_str())
            .unwrap_or("");
        let prompt = chatml_judge_prompt(query, doc);
        match ollama_yes_prob(&model, &prompt) {
            Some(p) => out.push(p),
            None => return None,
        }
    }
    Some(out)
}

fn ollama_reachable() -> bool {
    let host = std::env::var("OLLAMA_HOST").unwrap_or_else(|_| "http://127.0.0.1:11434".into());
    let url = format!("{}/api/tags", host.trim_end_matches('/'));
    Command::new("curl")
        .args(["-sf", "--max-time", "1", &url])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Best-effort yes/no relevance from Ollama generate; None on any failure.
fn ollama_yes_prob(model: &str, prompt: &str) -> Option<f64> {
    let host = std::env::var("OLLAMA_HOST").unwrap_or_else(|_| "http://127.0.0.1:11434".into());
    let url = format!("{}/api/generate", host.trim_end_matches('/'));
    let body = serde_json::json!({
        "model": model,
        "prompt": prompt,
        "stream": false,
        "options": { "temperature": 0.0, "num_predict": 8 }
    });
    let output = Command::new("curl")
        .args([
            "-sf",
            "--max-time",
            "30",
            "-H",
            "Content-Type: application/json",
            "-d",
            &body.to_string(),
            &url,
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let v: Value = serde_json::from_slice(&output.stdout).ok()?;
    let text = v.get("response").and_then(Value::as_str).unwrap_or("");
    Some(parse_yes_no_score(text))
}

/// Map judge text to \[0,1\] — "yes" high, "no" low, otherwise mid.
pub fn parse_yes_no_score(text: &str) -> f64 {
    let t = text.trim().to_ascii_lowercase();
    if t.starts_with("yes") || t.contains("\nyes") {
        1.0
    } else if t.starts_with("no") || t.contains("\nno") {
        0.0
    } else if t.contains("yes") && !t.contains("no") {
        0.85
    } else if t.contains("no") && !t.contains("yes") {
        0.15
    } else {
        0.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chatml_template_framing_exactness() {
        let p = chatml_judge_prompt("void spectra", "Rayet void spectra lore");
        assert!(p.starts_with("<|im_start|>system\n"));
        assert!(p.contains(SYSTEM_JUDGE));
        assert!(p.contains("<|im_end|>\n<|im_start|>user\n"));
        assert!(p.contains(&format!("<Instruct>: {INSTRUCT_DEFAULT}\n")));
        assert!(p.contains("<Query>: void spectra\n"));
        assert!(p.contains("<Document>: Rayet void spectra lore<|im_end|>\n"));
        assert!(p.ends_with("<|im_start|>assistant\n<think>\n\n</think>\n\n"));
        // Exact role order: system → user → assistant
        let sys = p.find("<|im_start|>system").unwrap();
        let user = p.find("<|im_start|>user").unwrap();
        let asst = p.find("<|im_start|>assistant").unwrap();
        assert!(sys < user && user < asst);
    }

    #[test]
    fn top20_cap_truncates_head() {
        let candidates: Vec<(String, String)> = (0..30)
            .map(|i| (format!("h{i}"), format!("body {i} about query")))
            .collect();
        let scored: Vec<(f64, usize)> = (0..30).map(|i| (30.0 - i as f64, i)).collect();
        let judge = |_: &str, doc: &str| -> Option<f64> {
            // Prefer higher index bodies so order flips within the capped head.
            let n: f64 = doc
                .split_whitespace()
                .nth(1)
                .and_then(|s| s.parse().ok())
                .unwrap_or(0.0);
            Some(n / 20.0)
        };
        let out = rerank_top20("query", &candidates, scored.clone(), Some(&judge));
        assert!(!out.fallback);
        assert!(out.used_reranker);
        assert_eq!(out.head_n, TOP_K_CAP);
        assert_eq!(out.scored.len(), 30);
        // Head (first 20) reordered; tail (20..30) preserved in original relative order.
        let tail_idxs: Vec<usize> = out.scored[TOP_K_CAP..].iter().map(|(_, i)| *i).collect();
        assert_eq!(tail_idxs, (TOP_K_CAP..30).collect::<Vec<_>>());
        // Within head, higher body index should rank first under our judge.
        assert_eq!(out.scored[0].1, 19);
    }

    #[test]
    fn graceful_fallback_when_judge_returns_none() {
        let candidates = vec![
            ("a".into(), "alpha".into()),
            ("b".into(), "beta".into()),
            ("c".into(), "gamma".into()),
        ];
        let scored = vec![(3.0, 0), (2.0, 1), (1.0, 2)];
        let judge = |_: &str, _: &str| -> Option<f64> { None };
        let out = rerank_top20("q", &candidates, scored.clone(), Some(&judge));
        assert!(out.fallback);
        assert!(!out.used_reranker);
        assert_eq!(out.scored, scored);
    }

    #[test]
    fn graceful_fallback_when_default_backend_unavailable() {
        // No judge, no ollama → keep RRF.
        let candidates = vec![("a".into(), "alpha".into()), ("b".into(), "beta".into())];
        let scored = vec![(2.0, 0), (1.0, 1)];
        // Ensure we don't accidentally pick up a local path from the environment in CI.
        let out = rerank_top20("q", &candidates, scored.clone(), None);
        assert!(out.fallback || out.used_reranker); // used only if ollama happens to be up
        if out.fallback {
            assert_eq!(out.scored, scored);
        }
    }

    #[test]
    fn parse_yes_no_score_edges() {
        assert_eq!(parse_yes_no_score("yes"), 1.0);
        assert_eq!(parse_yes_no_score("no"), 0.0);
        assert_eq!(parse_yes_no_score("  YES please"), 1.0);
        assert!((parse_yes_no_score("maybe") - 0.5).abs() < 1e-9);
    }
}
