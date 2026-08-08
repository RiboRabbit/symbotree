//! COGARCH-3509 — E2 quotient atlas PoC (archetype buckets over structural signature).
//!
//! Layer **above** STREAM: does not rewrite STREAM-302 math or marker dialect.
//! Buckets instances by hash-prefix / structural stream signature (not full
//! pairwise graph isomorphism). Greedy cover under budget \(B\) is approximate
//! (set-cover OPT is NP-hard / not tractable closed-form).
//!
//! Complexity:
//! - bucket build: \(O(n)\) expected with hashing
//! - greedy cover sort: \(O(n\log n)\)
//!
//! Token claim (empirical): billed cost \(\propto m+\sum_i O(\log s_i)\) (archetype
//! body + instance refs) vs \(\sum_i s_i\) when class sizes \(s_i\) are large.

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

/// Charter \(m^\star\) (WORLD-3300); PoC KPI uses softer reuse≥0.25 (μ≥4/3).
pub const M_STAR: f64 = 3.18;
/// Hex prefix length for H_node / signature keys (collision residual accepted).
pub const ARCHETYPE_PREFIX_LEN: usize = 16;
/// Compact instance-ref token proxy (path + archetype_id; no stream body).
/// Never billed above the full hub stream_tokens (refs must not inflate LAND*).
pub const INSTANCE_REF_TOKENS: usize = 8;
/// PoC reuse gate on monorepo corpus.
pub const REUSE_TARGET: f64 = 0.25;
/// Land token ratio gate vs baseline at same continent coverage.
pub const LAND_TOKEN_RATIO_TARGET: f64 = 0.85;

#[derive(Debug, Clone)]
pub struct QuotientInstance {
    pub path: String,
    pub continent: String,
    pub stream_tokens: usize,
    pub body: String,
    /// Root H_node hex when known; else empty (signature-only bucketing).
    pub h_node: String,
    pub value: f64,
}

#[derive(Debug, Clone)]
pub struct ArchetypeBucket {
    pub id: String,
    /// Indices into the instance slice.
    pub members: Vec<usize>,
    pub archetype_tokens: usize,
}

#[derive(Debug, Clone, Default)]
pub struct QuotientStats {
    pub n_instances: usize,
    pub m_archetypes: usize,
    pub reuse_rate: f64,
    pub mean_multiplicity: f64,
    pub billed_tokens: usize,
    pub baseline_tokens: usize,
    pub land_token_ratio: f64,
    pub covers_continents: usize,
}

/// [Algorithmic Master]: O(|body|) — strip retained names; hash coarse op set.
/// Mechanism borrowed from CACHE structural hashing: shape over token text.
/// Coarse IntentOp vocabulary set (order-invariant) raises reuse across Cargo
/// hubs that share control-flow vocabulary without stream identity — still not
/// graph iso. Collision residual accepted (ADR §6).
pub fn structural_signature(body: &str) -> String {
    const KEEP: &[&str] = &[
        "module", "class", "func", "block", "call", "decl", "match", "if", "else", "loop",
        "return", "try", "throw", "param", "type", "macro", "anchor",
    ];
    let mut present = [false; 17];
    for line in body.lines() {
        let op = line.split_whitespace().next().unwrap_or("");
        if let Some(idx) = KEEP.iter().position(|k| *k == op) {
            present[idx] = true;
        }
    }
    let mut joined = String::with_capacity(64);
    for (i, flag) in present.iter().enumerate() {
        if *flag {
            joined.push_str(KEEP[i]);
            joined.push('\n');
        }
    }
    let digest = Sha256::digest(joined.as_bytes());
    hex::encode(digest)
}

/// Archetype bucket key: structural stream signature (op skeleton).
/// Exact \(H_{\mathrm{node}}\) equality is too sparse across file roots for a PoC
/// atlas; prefix collisions on distinct roots would be false friends. Record
/// `h_node` on instances for honesty / CACHE stability checks, but bucket by
/// signature. [Out-of-the-Box]: constraint \(B\) + one-tool tax → compress
/// replies via signature classes, not a second MCP tool.
pub fn archetype_key(_h_node: &str, body: &str) -> String {
    let raw = structural_signature(body);
    if raw.len() <= ARCHETYPE_PREFIX_LEN {
        raw
    } else {
        raw[..ARCHETYPE_PREFIX_LEN].to_string()
    }
}

/// [Algorithmic Master]: O(n) expected bucket build via HashMap.
pub fn build_buckets(instances: &[QuotientInstance]) -> Vec<ArchetypeBucket> {
    let mut index: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, inst) in instances.iter().enumerate() {
        let key = archetype_key(&inst.h_node, &inst.body);
        index.entry(key).or_default().push(i);
    }
    let mut buckets: Vec<ArchetypeBucket> = index
        .into_iter()
        .map(|(id, members)| {
            let archetype_tokens = members
                .iter()
                .map(|&i| instances[i].stream_tokens)
                .max()
                .unwrap_or(0);
            ArchetypeBucket {
                id,
                members,
                archetype_tokens,
            }
        })
        .collect();
    // Stable-ish order for tests: larger classes first, then id.
    buckets.sort_by(|a, b| {
        b.members
            .len()
            .cmp(&a.members.len())
            .then_with(|| a.id.cmp(&b.id))
    });
    buckets
}

/// Greedy cover under token budget: prefer larger classes (more compression).
/// [Algorithmic Master]: O(n log n) sort + O(n) scan. Not OPT set-cover.
pub fn greedy_cover(
    instances: &[QuotientInstance],
    buckets: &[ArchetypeBucket],
    budget_tokens: usize,
) -> (Vec<usize>, QuotientStats) {
    let baseline_tokens: usize = instances.iter().map(|i| i.stream_tokens).sum();
    let mut selected_inst: Vec<usize> = Vec::new();
    let mut billed = 0usize;
    let mut continents = std::collections::HashSet::new();
    let mut classes_used = 0usize;

    for bucket in buckets {
        let mut rest = bucket.members.clone();
        // Charge full body once (largest member), refs for the rest.
        rest.sort_by_key(|&i| std::cmp::Reverse(instances[i].stream_tokens));
        let class_cost: usize = rest
            .iter()
            .enumerate()
            .map(|(k, &i)| {
                if k == 0 {
                    instances[i].stream_tokens
                } else {
                    INSTANCE_REF_TOKENS.min(instances[i].stream_tokens)
                }
            })
            .sum();
        if billed + class_cost > budget_tokens && !selected_inst.is_empty() {
            continue;
        }
        // Always admit at least one class so atlas is non-empty when budget tiny.
        if billed + class_cost > budget_tokens
            && selected_inst.is_empty()
            && class_cost > budget_tokens
        {
            // Take cheapest single member of this bucket.
            if let Some(&i) = bucket
                .members
                .iter()
                .min_by_key(|&&j| instances[j].stream_tokens)
            {
                selected_inst.push(i);
                billed = instances[i].stream_tokens.min(budget_tokens);
                continents.insert(instances[i].continent.as_str());
                classes_used = 1;
            }
            break;
        }
        for &i in &bucket.members {
            selected_inst.push(i);
            continents.insert(instances[i].continent.as_str());
        }
        billed += class_cost;
        classes_used += 1;
    }

    let n = selected_inst.len();
    let m = classes_used;
    let reuse = if n == 0 {
        0.0
    } else {
        (n.saturating_sub(m)) as f64 / n as f64
    };
    let mean_mult = if m == 0 { 0.0 } else { n as f64 / m as f64 };
    let selected_baseline: usize = selected_inst
        .iter()
        .map(|&i| instances[i].stream_tokens)
        .sum();
    let ratio = if selected_baseline == 0 {
        1.0
    } else {
        billed as f64 / selected_baseline as f64
    };

    let stats = QuotientStats {
        n_instances: n,
        m_archetypes: m,
        reuse_rate: reuse,
        mean_multiplicity: mean_mult,
        billed_tokens: billed,
        baseline_tokens: if selected_inst.is_empty() {
            baseline_tokens
        } else {
            selected_baseline
        },
        land_token_ratio: ratio,
        covers_continents: continents.len(),
    };
    (selected_inst, stats)
}

/// Emit land hub JSON rows: one archetype body per class + instance refs.
/// STREAM dialect unchanged — bodies still use existing marker lines.
pub fn emit_hub_rows<F>(
    instances: &[QuotientInstance],
    buckets: &[ArchetypeBucket],
    selected: &[usize],
    mut enrich: F,
) -> (Vec<Value>, QuotientStats)
where
    F: FnMut(Value, &QuotientInstance) -> Value,
{
    let selected_set: std::collections::HashSet<usize> = selected.iter().copied().collect();
    let mut first_of_class: HashMap<String, usize> = HashMap::new();
    for bucket in buckets {
        if let Some(&i) = bucket.members.iter().find(|&&j| selected_set.contains(&j)) {
            first_of_class.insert(bucket.id.clone(), i);
        }
    }

    let mut rows = Vec::with_capacity(selected.len());
    let mut billed = 0usize;
    let mut baseline = 0usize;
    let mut continents = std::collections::HashSet::new();

    for &i in selected {
        let inst = &instances[i];
        let key = archetype_key(&inst.h_node, &inst.body);
        let is_archetype = first_of_class.get(&key) == Some(&i);
        baseline += inst.stream_tokens;
        continents.insert(inst.continent.as_str());

        let row = if is_archetype {
            billed += inst.stream_tokens;
            enrich(
                json!({
                    "path": inst.path,
                    "continent": inst.continent,
                    "stream_tokens": inst.stream_tokens,
                    "body": preview_body_cap(&inst.body),
                    "role": "arch",
                    "aid": key,
                }),
                inst,
            )
        } else {
            let ref_cost = INSTANCE_REF_TOKENS.min(inst.stream_tokens);
            billed += ref_cost;
            enrich(
                json!({
                    "path": inst.path,
                    "continent": inst.continent,
                    "stream_tokens": ref_cost,
                    "body": "",
                    "role": "inst",
                    "aid": key,
                    "ref": true,
                }),
                inst,
            )
        };
        rows.push(row);
    }

    let n = selected.len();
    let m = first_of_class.len();
    let reuse = if n == 0 {
        0.0
    } else {
        (n.saturating_sub(m)) as f64 / n as f64
    };
    let stats = QuotientStats {
        n_instances: n,
        m_archetypes: m,
        reuse_rate: reuse,
        mean_multiplicity: if m == 0 { 0.0 } else { n as f64 / m as f64 },
        billed_tokens: billed,
        baseline_tokens: baseline,
        land_token_ratio: if baseline == 0 {
            1.0
        } else {
            billed as f64 / baseline as f64
        },
        covers_continents: continents.len(),
    };
    (rows, stats)
}

fn preview_body_cap(body: &str) -> String {
    const MAX_LINES: usize = 12;
    let mut out = String::new();
    for (i, line) in body.lines().enumerate() {
        if i >= MAX_LINES {
            break;
        }
        if i > 0 {
            out.push('\n');
        }
        out.push_str(line);
    }
    out
}

pub fn stats_json(stats: &QuotientStats) -> Value {
    // Compact envelope — floor land@3600 has ~1400 body tokens; a verbose
    // KPI object would push the 1-hub probe over reply_cap (CLOUD-1611).
    json!({
        "epoch": "E2",
        "ticket": "COGARCH-3509",
        "n": stats.n_instances,
        "m": stats.m_archetypes,
        "reuse": (stats.reuse_rate * 1000.0).round() / 1000.0,
        "mult": (stats.mean_multiplicity * 100.0).round() / 100.0,
        "ratio": (stats.land_token_ratio * 1000.0).round() / 1000.0,
        "billed": stats.billed_tokens,
        "base": stats.baseline_tokens,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inst(path: &str, continent: &str, body: &str, tokens: usize) -> QuotientInstance {
        QuotientInstance {
            path: path.into(),
            continent: continent.into(),
            stream_tokens: tokens,
            body: body.into(),
            h_node: String::new(),
            value: tokens as f64,
        }
    }

    #[test]
    fn bucket_build_is_linear_and_groups_by_signature() {
        let body_a = "func foo\nblock\nreturn";
        let body_b = "func bar\nblock\nreturn"; // same op skeleton
        let body_c = "class X\ndecl y";
        let instances = vec![
            inst("a.rs", "c1", body_a, 40),
            inst("b.rs", "c2", body_b, 40),
            inst("c.rs", "c3", body_c, 20),
        ];
        let buckets = build_buckets(&instances);
        assert_eq!(buckets.len(), 2);
        assert_eq!(structural_signature(body_a), structural_signature(body_b));
        let reuse = 1.0 - (buckets.len() as f64 / instances.len() as f64);
        assert!(reuse + 1e-9 >= 1.0 / 3.0);
    }

    #[test]
    fn greedy_cover_beats_baseline_when_classes_large() {
        let shared = "func run\nblock\nloop\nreturn";
        let mut instances = Vec::new();
        for i in 0..8 {
            instances.push(inst(&format!("f{i}.rs"), &format!("cont{i}"), shared, 100));
        }
        let buckets = build_buckets(&instances);
        let (_sel, stats) = greedy_cover(&instances, &buckets, 10_000);
        assert_eq!(stats.m_archetypes, 1);
        assert_eq!(stats.n_instances, 8);
        assert!(stats.reuse_rate + 1e-9 >= REUSE_TARGET);
        assert!(
            stats.land_token_ratio <= LAND_TOKEN_RATIO_TARGET + 1e-9,
            "ratio={}",
            stats.land_token_ratio
        );
        // billed = 100 + 7*8 = 156; baseline = 800; ratio = 0.195
        assert_eq!(stats.billed_tokens, 100 + 7 * INSTANCE_REF_TOKENS);
        assert_eq!(stats.baseline_tokens, 800);
    }

    #[test]
    fn emit_hub_rows_marks_instance_refs() {
        let shared = "module\ndecl a\ndecl b";
        let instances = vec![
            inst("a.rs", "alpha", shared, 50),
            inst("b.rs", "beta", shared, 50),
        ];
        let buckets = build_buckets(&instances);
        let (sel, _) = greedy_cover(&instances, &buckets, 10_000);
        let (rows, stats) = emit_hub_rows(&instances, &buckets, &sel, |v, _| v);
        assert_eq!(rows.len(), 2);
        let roles: Vec<&str> = rows.iter().map(|r| r["role"].as_str().unwrap()).collect();
        assert!(roles.contains(&"arch"));
        assert!(roles.contains(&"inst"));
        assert!(stats.land_token_ratio < 1.0);
    }

    #[test]
    fn h_node_does_not_override_signature_bucket() {
        let h = "abcdef0123456789ffffffffffffffffffffffffffffffffffffffffffffffff";
        let body = "func x\nblock";
        let key = archetype_key(h, body);
        let expected = &structural_signature(body)[..ARCHETYPE_PREFIX_LEN];
        assert_eq!(key, expected);
    }
}
