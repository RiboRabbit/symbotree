//! Rank `techniques.json` against a repo-building situation.
//!
//! Local decision surface for agents. Compiles to existing MCP primitives
//! (`pack_context` / `query_ast_node` / `execute_ast_surgery`). Never
//! registers a new MCP tool.

use crate::calls::{mcp_next_calls, source_paths_from_goal, ToolCall};
use crate::catalog::{known_app_ids, POWERED_BY_MCP};
use crate::techniques::{
    domain_counts, domain_purpose, find_title_case_insensitive, match_techniques,
    technique_catalog, tokenize, RankedTechnique,
};
use crate::TOOLSET_TICKET;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Intent {
    Explore,
    Implement,
    Fix,
    Refactor,
    Design,
    Scale,
    Secure,
    Test,
    Persist,
}

impl Intent {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Explore => "explore",
            Self::Implement => "implement",
            Self::Fix => "fix",
            Self::Refactor => "refactor",
            Self::Design => "design",
            Self::Scale => "scale",
            Self::Secure => "secure",
            Self::Test => "test",
            Self::Persist => "persist",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Situation {
    pub intent: Intent,
    pub tokens: Vec<String>,
    pub signals: Vec<String>,
    pub source_paths: Vec<String>,
    pub named_techniques: Vec<String>,
    pub domain_weights: Vec<(String, i32)>,
    pub apply: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Play {
    pub primary: Option<RankedTechnique>,
    pub supporting: Vec<RankedTechnique>,
    pub do_now: String,
    pub do_not: Vec<String>,
    pub confidence: u8,
    pub hand_off: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdviseReply {
    pub ok: bool,
    pub ticket: String,
    pub application: String,
    pub tool: String,
    pub mcp_tools_new: u32,
    pub powered_by: Vec<String>,
    pub catalog_count: usize,
    pub situation: Situation,
    pub ranked: Vec<RankedTechnique>,
    pub play: Play,
    pub next_calls: Vec<ToolCall>,
    pub local_invoke: Value,
    pub refuse_if: Vec<String>,
    pub stop_when: String,
}

#[derive(Debug, Clone, Copy)]
pub struct AdviseOpts<'a> {
    pub limit: usize,
    pub domain: Option<&'a str>,
}

impl Default for AdviseOpts<'static> {
    fn default() -> Self {
        Self {
            limit: 7,
            domain: None,
        }
    }
}

const HEAVY_DEFAULTS: &[&str] = &[
    "Event Sourcing",
    "Microservices",
    "Service Mesh Architecture",
    "Data Mesh",
    "Kappa Architecture",
    "Lambda Architecture",
    "Space-Based Architecture",
];

const YAGNI_TITLES: &[&str] = &[
    "You Aren't Gonna Need It",
    "Keep It Simple",
    "Don't Repeat Yourself",
];

/// Classify a free-text goal and rank catalog techniques for the next move.
pub fn advise(goal: &str, opts: AdviseOpts<'_>) -> AdviseReply {
    let situation = parse_situation(goal);
    let limit = opts.limit.clamp(1, 20);
    let mut ranked = rank_for_situation(&situation, opts.domain, limit);
    inject_principle_anchors(&situation, &mut ranked, limit);
    let play = build_play(&situation, &ranked);
    let next_calls = mcp_next_calls(goal);

    AdviseReply {
        ok: true,
        ticket: TOOLSET_TICKET.into(),
        application: "dev".into(),
        tool: "advise".into(),
        mcp_tools_new: 0,
        powered_by: POWERED_BY_MCP.iter().map(|s| (*s).to_string()).collect(),
        catalog_count: technique_catalog().count,
        situation,
        ranked,
        play,
        next_calls,
        local_invoke: json!({
            "bin": "symbotree-toolset",
            "app": "dev",
            "tool": "advise",
            "brief": goal,
        }),
        refuse_if: vec![
            "register a new MCP tool".into(),
            "widen autonomy-edge".into(),
            "execute_ast_surgery apply before dry_run".into(),
            "adopt Event Sourcing or Microservices unless the goal names them".into(),
            format!("unknown application (known: {})", known_app_ids().join(",")),
        ],
        stop_when: "ranked techniques chosen; pack existing source if listed; \
             dry-run apply only after a named node; do not invent MCP tools"
            .into(),
    }
}

pub fn domains_report() -> Value {
    let domains: Vec<Value> = domain_counts()
        .into_iter()
        .map(|(id, count, purpose)| {
            json!({
                "id": id,
                "count": count,
                "purpose": purpose,
            })
        })
        .collect();
    json!({
        "ticket": TOOLSET_TICKET,
        "catalog_count": technique_catalog().count,
        "mcp_tools_new": 0,
        "domains": domains,
    })
}

pub fn match_report(query: &str, domain: Option<&str>, limit: usize) -> Value {
    let hits = match_techniques(query, domain, limit.clamp(1, 50));
    json!({
        "ticket": TOOLSET_TICKET,
        "query": query,
        "domain": domain,
        "count": hits.len(),
        "mcp_tools_new": 0,
        "matches": hits,
    })
}

pub fn parse_situation(goal: &str) -> Situation {
    let lower = goal.to_ascii_lowercase();
    let tokens = tokenize(goal);
    let source_paths = source_paths_from_goal(goal);
    let apply =
        lower.contains("apply") || lower.contains("patch") || lower.contains("into existing");
    let intent = detect_intent(&lower);
    let domain_weights = domain_weights_from(&tokens, &lower, intent);
    let named_techniques = named_in_goal(goal);
    let mut signals = Vec::new();
    signals.push(format!("intent:{}", intent.as_str()));
    if apply {
        signals.push("apply".into());
    }
    if !source_paths.is_empty() {
        signals.push(format!("source_paths:{}", source_paths.len()));
    }
    for title in &named_techniques {
        signals.push(format!("named:{title}"));
    }
    for (domain, weight) in domain_weights.iter().take(3) {
        signals.push(format!("domain:{domain}={weight}"));
    }
    Situation {
        intent,
        tokens,
        signals,
        source_paths,
        named_techniques,
        domain_weights,
        apply,
    }
}

fn detect_intent(lower: &str) -> Intent {
    if contains_any(
        lower,
        &[
            "sql injection",
            "xss",
            "csrf",
            "cve",
            "authn",
            "authz",
            "encrypt",
            "secret",
            "privilege",
            "sandbox escape",
        ],
    ) || word_hit(
        lower,
        &["secure", "security", "auth", "jwt", "tls", "oauth"],
    ) {
        return Intent::Secure;
    }
    if word_hit(
        lower,
        &[
            "test", "tests", "flaky", "coverage", "tdd", "assert", "mock",
        ],
    ) {
        return Intent::Test;
    }
    if contains_any(
        lower,
        &[
            "timeout",
            "latency",
            "outage",
            "failover",
            "rate limit",
            "backoff",
            "circuit breaker",
            "hot shard",
        ],
    ) || word_hit(lower, &["scale", "resilience", "slo", "sli"])
    {
        return Intent::Scale;
    }
    if contains_any(
        lower,
        &["schema", "migration", "index", "postgres", "sqlite"],
    ) || word_hit(lower, &["migrate", "shard", "replica"])
    {
        return Intent::Persist;
    }
    if contains_any(lower, &["how should we", "architect"])
        || word_hit(lower, &["design", "architecture"])
    {
        return Intent::Design;
    }
    if contains_any(
        lower,
        &[
            "how does",
            "what is",
            "understand",
            "explain",
            "review",
            "compare",
        ],
    ) {
        return Intent::Explore;
    }
    if contains_any(
        lower,
        &["refactor", "clean up", "cleanup", "dedup", "simplify"],
    ) || word_hit(lower, &["yagni"])
    {
        return Intent::Refactor;
    }
    if contains_any(lower, &["bug", "crash", "panic", "regress", "broken"])
        || word_hit(lower, &["fix", "error", "fail", "failed"])
    {
        return Intent::Fix;
    }
    if word_hit(
        lower,
        &[
            "implement",
            "add",
            "build",
            "create",
            "compose",
            "ship",
            "write",
        ],
    ) {
        return Intent::Implement;
    }
    Intent::Explore
}

fn word_hit(hay: &str, words: &[&str]) -> bool {
    words.iter().any(|w| contains_word(hay, w))
}

fn contains_any(hay: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| hay.contains(n))
}

fn contains_word(hay: &str, word: &str) -> bool {
    let h = hay.as_bytes();
    let w = word.as_bytes();
    if w.is_empty() || w.len() > h.len() {
        return false;
    }
    let ident = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-');
    let mut i = 0;
    while i + w.len() <= h.len() {
        if &h[i..i + w.len()] == w {
            let before_ok = i == 0 || !ident(h[i - 1]);
            let after = i + w.len();
            let after_ok = after == h.len() || !ident(h[after]);
            if before_ok && after_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn named_in_goal(goal: &str) -> Vec<String> {
    let lower = goal.to_ascii_lowercase();
    technique_catalog()
        .techniques
        .iter()
        .filter(|t| {
            let title = t.title.to_ascii_lowercase();
            title.len() >= 4 && lower.contains(&title)
        })
        .map(|t| t.title.clone())
        .collect()
}

fn domain_weights_from(tokens: &[String], lower: &str, intent: Intent) -> Vec<(String, i32)> {
    let mut weights: Vec<(String, i32)> = Vec::new();
    let bump = |weights: &mut Vec<(String, i32)>, domain: &str, n: i32| {
        if let Some((_, w)) = weights.iter_mut().find(|(d, _)| d == domain) {
            *w += n;
        } else {
            weights.push((domain.to_string(), n));
        }
    };

    let lexicon: &[(&str, &str, i32)] = &[
        ("factory", "gof_creational", 3),
        ("singleton", "gof_creational", 3),
        ("builder", "gof_creational", 3),
        ("adapter", "gof_structural", 3),
        ("facade", "gof_structural", 3),
        ("proxy", "gof_structural", 3),
        ("decorator", "gof_structural", 3),
        ("observer", "gof_behavioral", 3),
        ("strategy", "gof_behavioral", 3),
        ("command", "gof_behavioral", 2),
        ("visitor", "gof_behavioral", 3),
        ("coupling", "grasp", 3),
        ("cohesion", "grasp", 3),
        ("refactor", "solid_principles", 3),
        ("yagni", "solid_principles", 4),
        ("dry", "solid_principles", 3),
        ("kiss", "solid_principles", 3),
        ("inject", "solid_principles", 2),
        ("interface", "solid_principles", 2),
        ("microservice", "architecture_style", 4),
        ("hexagonal", "architecture_style", 4),
        ("cqrs", "architecture_style", 4),
        ("monolith", "architecture_style", 3),
        ("gateway", "architecture_style", 2),
        ("architect", "architecture_style", 3),
        ("timeout", "cloud_resilience", 4),
        ("retry", "cloud_resilience", 3),
        ("circuit", "cloud_resilience", 4),
        ("backoff", "cloud_resilience", 3),
        ("cache", "cloud_resilience", 3),
        ("latency", "cloud_resilience", 3),
        ("outage", "cloud_resilience", 3),
        ("failover", "cloud_resilience", 3),
        ("sql", "data_storage", 3),
        ("schema", "data_storage", 3),
        ("index", "data_storage", 3),
        ("postgres", "data_storage", 3),
        ("sqlite", "data_storage", 3),
        ("shard", "data_storage", 3),
        ("sort", "algorithm", 2),
        ("graph", "algorithm", 2),
        ("parse", "algorithm", 2),
        ("queue", "integration_eip", 3),
        ("pubsub", "integration_eip", 3),
        ("kafka", "integration_eip", 3),
        ("message", "integration_eip", 2),
        ("broker", "integration_eip", 2),
        ("react", "frontend_ui", 3),
        ("css", "frontend_ui", 3),
        ("html", "frontend_ui", 3),
        ("landing", "frontend_ui", 3),
        ("webpage", "frontend_ui", 3),
        ("component", "frontend_ui", 2),
        ("rest", "api_protocol", 3),
        ("grpc", "api_protocol", 3),
        ("graphql", "api_protocol", 3),
        ("endpoint", "api_protocol", 3),
        ("webhook", "api_protocol", 3),
        ("idempotent", "api_protocol", 3),
        ("jwt", "security", 3),
        ("oauth", "security", 3),
        ("xss", "security", 4),
        ("csrf", "security", 4),
        ("encrypt", "security", 3),
        ("secret", "security", 3),
        ("tls", "security", 3),
        ("injection", "security", 4),
        ("test", "testing_quality", 3),
        ("flaky", "testing_quality", 4),
        ("mock", "testing_quality", 3),
        ("tdd", "testing_quality", 3),
        ("raft", "distributed_consensus", 4),
        ("consensus", "distributed_consensus", 4),
        ("quorum", "distributed_consensus", 3),
        ("replica", "distributed_consensus", 2),
        ("rag", "ai_agents", 5),
        ("llm", "ai_agents", 4),
        ("agent", "ai_agents", 4),
        ("embedding", "ai_agents", 3),
        ("prompt", "ai_agents", 3),
        ("gitops", "devops_sre", 4),
        ("kubernetes", "devops_sre", 3),
        ("sre", "devops_sre", 3),
        ("platform", "devops_sre", 2),
        ("slsa", "security", 4),
        ("sbom", "security", 3),
        ("passkey", "security", 4),
        ("webauthn", "security", 4),
        ("iceberg", "data_storage", 3),
        ("lakehouse", "data_storage", 3),
        ("htmx", "frontend_ui", 3),
    ];

    for tok in tokens {
        for (key, domain, n) in lexicon {
            if tok == *key {
                bump(&mut weights, domain, *n);
            }
        }
    }
    if contains_any(
        lower,
        &["sql injection", "parameterized", "prepared statement"],
    ) {
        bump(&mut weights, "security", 6);
    }
    if contains_any(lower, &["event sourcing", "event-driven"]) {
        bump(&mut weights, "architecture_style", 4);
    }
    if contains_any(lower, &["rate limit", "circuit breaker", "bulkhead"]) {
        bump(&mut weights, "cloud_resilience", 5);
    }

    match intent {
        Intent::Implement | Intent::Refactor => bump(&mut weights, "solid_principles", 3),
        Intent::Fix => {
            bump(&mut weights, "testing_quality", 3);
            bump(&mut weights, "solid_principles", 2);
        }
        Intent::Design => bump(&mut weights, "architecture_style", 4),
        Intent::Scale => bump(&mut weights, "cloud_resilience", 5),
        Intent::Secure => bump(&mut weights, "security", 5),
        Intent::Test => bump(&mut weights, "testing_quality", 5),
        Intent::Persist => bump(&mut weights, "data_storage", 5),
        Intent::Explore => {}
    }

    weights.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    weights
}

fn rank_for_situation(
    situation: &Situation,
    domain_filter: Option<&str>,
    limit: usize,
) -> Vec<RankedTechnique> {
    let goal_tokens = &situation.tokens;
    let named = &situation.named_techniques;
    let mut ranked: Vec<RankedTechnique> = technique_catalog()
        .techniques
        .iter()
        .filter(|t| {
            domain_filter
                .map(|d| t.domain.eq_ignore_ascii_case(d))
                .unwrap_or(true)
        })
        .filter_map(|t| {
            let mut score = 0;
            let title_l = t.title.to_ascii_lowercase();
            if named.iter().any(|n| n.eq_ignore_ascii_case(&t.title)) {
                score += 60 + title_l.len().min(24) as i32;
            }
            let title_tokens = tokenize(&t.title);
            if !title_tokens.is_empty() {
                let overlap = title_tokens
                    .iter()
                    .filter(|tok| goal_tokens.iter().any(|g| g == *tok))
                    .count();
                if overlap > 0 {
                    score += (overlap as i32) * 10;
                    if overlap == title_tokens.len() {
                        score += 12;
                    }
                }
            }
            if let Some((_, w)) = situation
                .domain_weights
                .iter()
                .find(|(d, _)| d == &t.domain)
            {
                score += *w * 4;
            }
            if score <= 0 {
                return None;
            }
            Some(RankedTechnique::from_technique(
                t,
                score,
                why_for(t, situation),
            ))
        })
        .collect();
    ranked.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.id.cmp(&b.id)));
    ranked.truncate(limit);
    ranked
}

fn why_for(t: &crate::techniques::Technique, situation: &Situation) -> String {
    if situation
        .named_techniques
        .iter()
        .any(|n| n.eq_ignore_ascii_case(&t.title))
    {
        return format!("goal names this technique ({})", t.domain);
    }
    if let Some((_, w)) = situation
        .domain_weights
        .iter()
        .find(|(d, _)| d == &t.domain)
    {
        return format!(
            "{} (domain weight {w}) — {}",
            t.domain,
            domain_purpose(&t.domain)
        );
    }
    format!("{} — {}", t.domain, domain_purpose(&t.domain))
}

fn inject_principle_anchors(
    situation: &Situation,
    ranked: &mut Vec<RankedTechnique>,
    limit: usize,
) {
    let wants_yagni = matches!(
        situation.intent,
        Intent::Implement | Intent::Refactor | Intent::Fix
    ) && !situation.named_techniques.iter().any(|t| {
        let l = t.to_ascii_lowercase();
        l.contains("microservice") || l.contains("event sourcing") || l.contains("cqrs")
    });
    if !wants_yagni {
        return;
    }
    for title in YAGNI_TITLES {
        if ranked.iter().any(|r| r.title.eq_ignore_ascii_case(title)) {
            continue;
        }
        if let Some(t) = find_title_case_insensitive(title) {
            ranked.push(RankedTechnique::from_technique(
                t,
                18,
                "default implement rail: reuse, then smallest change",
            ));
        }
    }
    ranked.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.id.cmp(&b.id)));
    ranked.truncate(limit);
}

fn build_play(situation: &Situation, ranked: &[RankedTechnique]) -> Play {
    let primary = ranked.first().cloned();
    let supporting: Vec<RankedTechnique> = ranked.iter().skip(1).take(3).cloned().collect();
    let gap = match (ranked.first(), ranked.get(1)) {
        (Some(a), Some(b)) => a.score.saturating_sub(b.score),
        (Some(_), None) => 20,
        _ => 0,
    };
    let confidence = if ranked.is_empty() {
        20
    } else if !situation.named_techniques.is_empty() {
        90
    } else {
        (45 + gap.clamp(0, 40)
            + if situation.source_paths.is_empty() {
                0
            } else {
                10
            })
        .min(92) as u8
    };

    let do_now = do_now_line(situation, primary.as_ref());
    let do_not = do_not_lines(situation);
    let hand_off = ui_handoff(situation);

    Play {
        primary,
        supporting,
        do_now,
        do_not,
        confidence,
        hand_off,
    }
}

fn do_now_line(situation: &Situation, primary: Option<&RankedTechnique>) -> String {
    let named = primary
        .map(|p| format!("{} ({})", p.title, p.domain))
        .unwrap_or_else(|| "catalog overlap".into());
    if !situation.source_paths.is_empty() && situation.apply {
        return format!(
            "Pack {} then query the named node and dry-run surgery. Primary: {named}.",
            situation.source_paths[0]
        );
    }
    if !situation.source_paths.is_empty() {
        return format!(
            "Pack {} before choosing structure. Primary: {named}.",
            situation.source_paths[0]
        );
    }
    match situation.intent {
        Intent::Explore => format!("Read existing structure first. Primary: {named}."),
        Intent::Implement => {
            format!("Reuse in-tree, then stdlib, then one smallest change. Primary: {named}.")
        }
        Intent::Fix => format!("Reproduce, then the smallest fail-closed patch. Primary: {named}."),
        Intent::Refactor => {
            format!("Keep behaviour; extract only a named smell. Primary: {named}.")
        }
        Intent::Design => {
            format!("Stay with one style; do not add a second architecture. Primary: {named}.")
        }
        Intent::Scale => {
            format!("Measure the failing SLO, then one resilience pattern. Primary: {named}.")
        }
        Intent::Secure => {
            format!("Fail closed; do not add a framework for one sink. Primary: {named}.")
        }
        Intent::Test => {
            format!("One deterministic test around the failing behaviour. Primary: {named}.")
        }
        Intent::Persist => {
            format!("Migrate schema explicitly; do not shard first. Primary: {named}.")
        }
    }
}

fn do_not_lines(situation: &Situation) -> Vec<String> {
    let mut out = vec![
        "Do not register a new MCP tool.".into(),
        "Do not apply AST surgery before a dry_run.".into(),
    ];
    let named_l: Vec<String> = situation
        .named_techniques
        .iter()
        .map(|t| t.to_ascii_lowercase())
        .collect();
    for heavy in HEAVY_DEFAULTS {
        let l = heavy.to_ascii_lowercase();
        if !named_l.iter().any(|n| n.contains(&l)) {
            out.push(format!(
                "Do not reach for {heavy} unless the goal names it."
            ));
        }
    }
    if situation.intent == Intent::Implement {
        out.push("Do not introduce a second architectural style in this change.".into());
    }
    out
}

fn ui_handoff(situation: &Situation) -> Option<Value> {
    let ui_w = situation
        .domain_weights
        .iter()
        .find(|(d, _)| d == "frontend_ui")
        .map(|(_, w)| *w)
        .unwrap_or(0);
    if ui_w >= 3
        && matches!(
            situation.intent,
            Intent::Implement | Intent::Design | Intent::Explore
        )
        && situation
            .domain_weights
            .iter()
            .filter(|(d, _)| d != "frontend_ui")
            .all(|(_, w)| *w <= ui_w)
    {
        Some(json!({
            "app": "ui",
            "tool": "compose",
            "why": "frontend_ui dominates — use the Atelier app, not a new frontend stack"
        }))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advise_names_circuit_breaker() {
        let r = advise(
            "timeouts and retries: add a circuit breaker to the payment client",
            AdviseOpts::default(),
        );
        assert_eq!(r.mcp_tools_new, 0);
        assert!(r.catalog_count >= 1000);
        assert_eq!(r.play.primary.as_ref().unwrap().title, "Circuit Breaker");
        assert_eq!(r.situation.intent, Intent::Scale);
    }

    #[test]
    fn implement_without_architecture_keeps_yagni() {
        let r = advise(
            "implement a helper that formats dates in this crate",
            AdviseOpts::default(),
        );
        assert_eq!(r.situation.intent, Intent::Implement);
        assert!(r
            .ranked
            .iter()
            .any(|t| t.title == "You Aren't Gonna Need It"));
        assert!(r.play.do_not.iter().any(|d| d.contains("Microservices")));
    }

    #[test]
    fn sql_injection_fix_ranks_security() {
        let r = advise(
            "fix sql injection in crates/symbotree-daemon/src/platform.rs",
            AdviseOpts::default(),
        );
        assert_eq!(r.situation.intent, Intent::Secure);
        assert_eq!(r.situation.source_paths.len(), 1);
        assert_eq!(r.next_calls[0].tool, "pack_context");
        assert!(r.ranked.iter().any(|t| t.domain == "security"));
    }

    #[test]
    fn advise_ranks_rag() {
        let r = advise(
            "add retrieval-augmented generation to the search path",
            AdviseOpts::default(),
        );
        assert_eq!(
            r.play.primary.as_ref().unwrap().title,
            "Retrieval-Augmented Generation"
        );
        assert_eq!(r.play.primary.as_ref().unwrap().domain, "ai_agents");
    }

    #[test]
    fn landing_page_hands_off_to_ui() {
        let r = advise(
            "compose a glacier landing page with kinetic type",
            AdviseOpts::default(),
        );
        assert!(r.play.hand_off.is_some());
        assert_eq!(r.play.hand_off.unwrap()["app"], "ui");
    }
}
