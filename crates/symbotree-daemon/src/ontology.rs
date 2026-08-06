//! WORLD-3304: deterministic locus ontology (κ/Φ/α) + contextual σ(v|C).
//!
//! No LLM scoring and no online weight learning (E1). Fixed w(C) for
//! C ∈ {explore, security, heal, latency}:
//!
//! ```text
//! σ(v|C) = tanh(w(C)ᵀ s(v)) ∈ (−1, 1)
//! ```

use serde_json::{json, Value};
use std::path::Path;
use symbotree_core::Language;

/// Feature dimension count for s(v).
pub const FEATURE_DIM: usize = 10;

/// Soft roam/travel bias multiplier: value *= e^{β σ}. Small so eviction ≻ clamp.
pub const SIGMA_BIAS_BETA: f64 = 0.35;

/// Quest / scoring context C.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QuestContext {
    #[default]
    Explore,
    Security,
    Heal,
    Latency,
}

impl QuestContext {
    pub fn parse(raw: Option<&str>) -> Result<Self, String> {
        match raw.map(str::trim).filter(|s| !s.is_empty()) {
            None => Ok(Self::Explore),
            Some(s) => match s.to_ascii_lowercase().as_str() {
                "explore" => Ok(Self::Explore),
                "security" => Ok(Self::Security),
                "heal" => Ok(Self::Heal),
                "latency" => Ok(Self::Latency),
                other => Err(format!(
                    "pack_context quest `context` must be explore|security|heal|latency, got `{other}`"
                )),
            },
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Explore => "explore",
            Self::Security => "security",
            Self::Heal => "heal",
            Self::Latency => "latency",
        }
    }

    /// Fixed w(C) — no online calibration in WORLD-3304.
    pub fn weights(self) -> [f64; FEATURE_DIM] {
        match self {
            // Prefer libs / entry / coverage; downweight secret/risk.
            Self::Explore => [1.2, 0.4, -0.8, 0.1, 0.2, 0.9, -0.6, -1.0, -0.5, 0.15],
            // Prefer auth/secret/sast/mask; downweight pure explore libs.
            Self::Security => [-0.2, -0.1, 1.5, 0.2, -0.1, -0.2, 1.2, 1.4, 1.0, 0.05],
            // Prefer heal/surgery/decoder/closed-loop surfaces.
            Self::Heal => [0.1, 0.3, 0.2, 1.5, -0.2, 0.2, 0.3, -0.4, 0.6, 0.1],
            // Prefer hot-path stream/daemon; penalize large dump proxies.
            Self::Latency => [0.3, -0.4, -0.2, -0.1, 1.4, 0.5, -0.3, -0.2, -0.2, -0.9],
        }
    }
}

/// Deterministic locus kind κ from Tree-sitter language + path/crate priors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocusKind {
    Module,
    Lib,
    Test,
    Config,
    SecretBearing,
    Bridge,
    HotPath,
    HealSurface,
    Source,
}

impl LocusKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Module => "module",
            Self::Lib => "lib",
            Self::Test => "test",
            Self::Config => "config",
            Self::SecretBearing => "secret_bearing",
            Self::Bridge => "bridge",
            Self::HotPath => "hot_path",
            Self::HealSurface => "heal_surface",
            Self::Source => "source",
        }
    }
}

/// Scored locus ontology + honesty fields.
#[derive(Debug, Clone)]
pub struct LocusOntology {
    pub kind: LocusKind,
    pub properties: Value,
    pub affordances: Vec<&'static str>,
    pub refused_verbs: Vec<&'static str>,
    pub features: [f64; FEATURE_DIM],
    pub score: f64,
    pub score_axes: Value,
    pub confidence: f64,
}

fn path_lower(path: &str) -> String {
    path.replace('\\', "/").to_ascii_lowercase()
}

fn file_name(path: &str) -> &str {
    Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
}

/// Classify κ from language + path priors (deterministic; no LLM).
pub fn classify_kind(path: &str, masked: bool) -> LocusKind {
    let p = path_lower(path);
    let name = file_name(path).to_ascii_lowercase();
    if masked
        || p.contains("secret")
        || p.contains("credential")
        || p.contains("vault")
        || name.contains("secret")
    {
        return LocusKind::SecretBearing;
    }
    if p.contains("/tests/")
        || p.contains("/test/")
        || name.starts_with("test_")
        || name.ends_with("_test.rs")
        || name.ends_with("_test.py")
    {
        return LocusKind::Test;
    }
    if name == "cargo.toml"
        || name.ends_with(".yaml")
        || name.ends_with(".yml")
        || name.ends_with(".json")
        || name == "makefile"
    {
        return LocusKind::Config;
    }
    if p.contains("heal")
        || p.contains("closed_loop")
        || p.contains("surgery")
        || p.contains("decoder")
        || p.contains("promote")
    {
        return LocusKind::HealSurface;
    }
    if p.contains("symbotree-stream")
        || p.contains("symbotree-daemon")
        || p.contains("/rank.")
        || p.contains("/serialize.")
        || p.contains("platform.rs")
    {
        return LocusKind::HotPath;
    }
    if p.contains("orchestrator") || p.contains("bridge") {
        return LocusKind::Bridge;
    }
    if name == "lib.rs" || name == "mod.rs" || name == "__init__.py" {
        return LocusKind::Lib;
    }
    if name == "main.rs" || name == "main.py" || name == "main.go" {
        return LocusKind::Module;
    }
    let lang = Language::from_path(path);
    if matches!(lang, Language::Unknown) {
        LocusKind::Config
    } else {
        LocusKind::Source
    }
}

/// Cheap structural / path / mask / SAST-shape feature vector s(v).
pub fn feature_vector(
    path: &str,
    continent: &str,
    stream_tokens: usize,
    masked: bool,
) -> [f64; FEATURE_DIM] {
    let p = path_lower(path);
    let name = file_name(path).to_ascii_lowercase();
    let c = continent.to_ascii_lowercase();
    let kind = classify_kind(path, masked);

    let path_libness = if matches!(kind, LocusKind::Lib | LocusKind::Module) {
        1.0
    } else if name.ends_with(".rs") || name.ends_with(".py") {
        0.35
    } else {
        0.05
    };
    let path_testness = if matches!(kind, LocusKind::Test) {
        1.0
    } else {
        0.0
    };
    let path_security = if matches!(kind, LocusKind::SecretBearing)
        || p.contains("allowlist")
        || p.contains("auth")
        || p.contains("sast")
        || p.contains("mask")
        || c.contains("sast")
        || c.contains("cache") && (p.contains("secret") || masked)
    {
        1.0
    } else if p.contains("allowlist") || c.contains("sast") {
        0.7
    } else {
        0.0
    };
    let path_heal = if matches!(kind, LocusKind::HealSurface) {
        1.0
    } else if p.contains("heal") || c.contains("decoder") {
        0.6
    } else {
        0.0
    };
    let path_hotpath = if matches!(kind, LocusKind::HotPath) {
        1.0
    } else if c.contains("stream") || c.contains("daemon") {
        0.55
    } else {
        0.1
    };
    let kind_entry = if matches!(kind, LocusKind::Lib | LocusKind::Module) {
        1.0
    } else {
        0.0
    };
    let kind_risk = if matches!(kind, LocusKind::SecretBearing) {
        1.0
    } else if path_security > 0.0 {
        0.55
    } else {
        0.0
    };
    let mask_secret = if masked { 1.0 } else { 0.0 };
    let sast_risk = if c.contains("sast") || p.contains("sast") || p.contains("finding") {
        1.0
    } else if path_security > 0.5 {
        0.45
    } else {
        0.0
    };
    // Log-scaled size proxy in [0, 1].
    let size_proxy = ((stream_tokens as f64 + 1.0).ln() / 8.0).clamp(0.0, 1.0);

    [
        path_libness,
        path_testness,
        path_security,
        path_heal,
        path_hotpath,
        kind_entry,
        kind_risk,
        mask_secret,
        sast_risk,
        size_proxy,
    ]
}

/// σ(v|C) = tanh(w(C)ᵀ s(v)).
pub fn sigma(features: &[f64; FEATURE_DIM], ctx: QuestContext) -> f64 {
    let w = ctx.weights();
    let mut dot = 0.0;
    for i in 0..FEATURE_DIM {
        dot += w[i] * features[i];
    }
    dot.tanh()
}

/// Affordances α gated by kind + mask + path. Illegal verbs listed in refused.
pub fn affordances(kind: LocusKind, masked: bool) -> (Vec<&'static str>, Vec<&'static str>) {
    let mut allowed = vec!["read", "pack", "scan"];
    let mut refused = Vec::new();
    if masked || kind == LocusKind::SecretBearing {
        // Masked / secret-bearing: pack (masked stream) ok; raw pack + edit refused.
        refused.push("raw_pack");
        refused.push("edit");
    } else {
        match kind {
            LocusKind::Config => {
                allowed.push("edit");
                refused.push("heal");
            }
            LocusKind::HealSurface => {
                allowed.push("edit");
                allowed.push("heal");
            }
            LocusKind::HotPath | LocusKind::Lib | LocusKind::Module | LocusKind::Source => {
                allowed.push("edit");
            }
            LocusKind::Test => {
                allowed.push("edit");
                refused.push("heal");
            }
            LocusKind::Bridge => {
                refused.push("heal");
            }
            LocusKind::SecretBearing => {
                refused.push("raw_pack");
                refused.push("edit");
            }
        }
    }
    allowed.sort_unstable();
    allowed.dedup();
    refused.sort_unstable();
    refused.dedup();
    (allowed, refused)
}

/// Full ontology + honesty for one locus under context C.
pub fn score_locus(
    path: &str,
    continent: &str,
    stream_tokens: usize,
    masked: bool,
    ctx: QuestContext,
) -> LocusOntology {
    let kind = classify_kind(path, masked);
    let features = feature_vector(path, continent, stream_tokens, masked);
    let score = sigma(&features, ctx);
    let (aff, refused) = affordances(kind, masked);
    let lang = Language::from_path(path);
    let properties = json!({
        "language": format!("{lang:?}").to_ascii_lowercase(),
        "continent": continent,
        "stream_tokens": stream_tokens,
        "masked": masked,
        "path_priors": {
            "security": features[2],
            "heal": features[3],
            "hot_path": features[4],
        },
    });
    // Confidence: how peaked |σ| is plus feature mass (deterministic proxy).
    let mass: f64 = features.iter().map(|x| x.abs()).sum::<f64>() / FEATURE_DIM as f64;
    let confidence = (0.35 + 0.45 * score.abs() + 0.2 * mass).clamp(0.0, 1.0);
    let score_axes = json!({
        "explore": (sigma(&features, QuestContext::Explore) * 1000.0).round() / 1000.0,
        "security": (sigma(&features, QuestContext::Security) * 1000.0).round() / 1000.0,
        "heal": (sigma(&features, QuestContext::Heal) * 1000.0).round() / 1000.0,
        "latency": (sigma(&features, QuestContext::Latency) * 1000.0).round() / 1000.0,
    });
    LocusOntology {
        kind,
        properties,
        affordances: aff,
        refused_verbs: refused,
        features,
        score: (score * 1000.0).round() / 1000.0,
        score_axes,
        confidence: (confidence * 1000.0).round() / 1000.0,
    }
}

/// Compact honesty + ontology fields for a locus JSON row.
pub fn locus_honesty_fields(onto: &LocusOntology, ctx: QuestContext) -> Value {
    let mut hints = Vec::new();
    for verb in &onto.refused_verbs {
        hints.push(format!("refuse:{verb}"));
    }
    if onto.kind == LocusKind::SecretBearing || onto.refused_verbs.contains(&"raw_pack") {
        hints.push("secret-masked → no raw pack".into());
    }
    json!({
        "kind": onto.kind.as_str(),
        "properties": onto.properties,
        "affordances": onto.affordances,
        "affordance_hints": hints,
        "score": onto.score,
        "score_axes": onto.score_axes,
        "context": ctx.as_str(),
        "confidence": onto.confidence,
    })
}

/// Merge honesty fields into an existing locus JSON object.
pub fn attach_locus_ontology(row: &mut Value, onto: &LocusOntology, ctx: QuestContext) {
    if let Some(obj) = row.as_object_mut() {
        let honesty = locus_honesty_fields(onto, ctx);
        if let Some(map) = honesty.as_object() {
            for (k, v) in map {
                obj.insert(k.clone(), v.clone());
            }
        }
    }
}

/// e^{β σ} bias factor (β = [`SIGMA_BIAS_BETA`]).
pub fn sigma_bias(score: f64) -> f64 {
    (SIGMA_BIAS_BETA * score).exp()
}

/// Body / path secret signal (CACHE-203 `#CRED_` or secret-kind path).
pub fn is_masked_signal(path: &str, body: &str) -> bool {
    body.contains("#CRED_")
        || path_lower(path).contains("secret")
        || file_name(path).to_ascii_lowercase().contains("secret")
}

/// Continent-level mean σ under C (path prior on crate id when no hubs).
pub fn continent_mean_sigma(
    continent_id: &str,
    hubs: &[(String, usize, bool)],
    ctx: QuestContext,
) -> f64 {
    if hubs.is_empty() {
        let path = format!("crates/{continent_id}/src/lib.rs");
        let features = feature_vector(&path, continent_id, 64, false);
        return (sigma(&features, ctx) * 1000.0).round() / 1000.0;
    }
    let mut sum = 0.0;
    for (path, tokens, masked) in hubs {
        let features = feature_vector(path, continent_id, *tokens, *masked);
        sum += sigma(&features, ctx);
    }
    ((sum / hubs.len() as f64) * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sigma_explore_vs_security_can_flip_sign_on_secret_fixture() {
        // Fixture: secret-bearing / mask path — security ↑, explore ↓ (sign flip).
        let path = "crates/symbotree-cache/src/secret_masking.rs";
        let features = feature_vector(path, "symbotree-cache", 120, true);
        let explore = sigma(&features, QuestContext::Explore);
        let security = sigma(&features, QuestContext::Security);
        assert!(
            explore < 0.0,
            "explore σ should be negative on secret fixture, got {explore}"
        );
        assert!(
            security > 0.0,
            "security σ should be positive on secret fixture, got {security}"
        );
        assert_ne!(explore.signum(), security.signum());
    }

    #[test]
    fn sigma_explore_positive_on_lib_fixture() {
        let path = "crates/symbotree-stream/src/lib.rs";
        let features = feature_vector(path, "symbotree-stream", 80, false);
        let explore = sigma(&features, QuestContext::Explore);
        assert!(
            explore > 0.0,
            "explore σ should be positive on lib hub, got {explore}"
        );
    }

    #[test]
    fn affordance_gate_refuses_raw_pack_on_secret_masked() {
        let (allowed, refused) = affordances(LocusKind::SecretBearing, true);
        assert!(allowed.contains(&"pack"));
        assert!(refused.contains(&"raw_pack"));
        assert!(!allowed.contains(&"edit") || refused.contains(&"edit"));
        let onto = score_locus(
            "samples/secrets/api_key.rs",
            "samples",
            40,
            true,
            QuestContext::Security,
        );
        assert_eq!(onto.kind, LocusKind::SecretBearing);
        assert!(onto.refused_verbs.contains(&"raw_pack"));
        let honesty = locus_honesty_fields(&onto, QuestContext::Security);
        let hints = honesty["affordance_hints"].as_array().unwrap();
        assert!(hints.iter().any(|h| h.as_str().unwrap().contains("raw")));
    }

    #[test]
    fn no_llm_baseline_is_deterministic() {
        let a = score_locus(
            "crates/symbotree-daemon/src/world.rs",
            "symbotree-daemon",
            200,
            false,
            QuestContext::Explore,
        );
        let b = score_locus(
            "crates/symbotree-daemon/src/world.rs",
            "symbotree-daemon",
            200,
            false,
            QuestContext::Explore,
        );
        assert_eq!(a.score, b.score);
        assert_eq!(a.kind, b.kind);
        assert_eq!(a.confidence, b.confidence);
    }
}
