//! Embedded software-technique catalog (`data/techniques.json`).
//!
//! Titles only. Agents rank and decide locally; the daemon catalog stays
//! frozen (`mcp_tools_new=0`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

const RAW: &str = include_str!("../data/techniques.json");

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Technique {
    pub id: u32,
    pub title: String,
    pub domain: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct CatalogFile {
    ticket: String,
    count: usize,
    techniques: Vec<Technique>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TechniqueCatalog {
    pub ticket: String,
    pub count: usize,
    pub techniques: Vec<Technique>,
}

static CATALOG: OnceLock<TechniqueCatalog> = OnceLock::new();

pub fn technique_catalog() -> &'static TechniqueCatalog {
    CATALOG.get_or_init(|| {
        let file: CatalogFile = serde_json::from_str(RAW).expect("techniques.json must parse");
        TechniqueCatalog {
            ticket: file.ticket,
            count: file.count,
            techniques: file.techniques,
        }
    })
}

pub fn domain_purpose(domain: &str) -> &'static str {
    match domain {
        "gof_creational" => "Gang of Four object-creation patterns",
        "gof_structural" => "Gang of Four structure and wrapping patterns",
        "gof_behavioral" => "Gang of Four object-collaboration patterns",
        "grasp" => "GRASP responsibility assignment",
        "solid_principles" => "SOLID and related design principles",
        "architecture_style" => "Application and system architecture",
        "cloud_resilience" => "Reliability, caching, and operational hardening",
        "data_storage" => "Databases, indexes, and storage engines",
        "algorithm" => "Named algorithms and computational methods",
        "integration_eip" => "Enterprise integration and messaging",
        "frontend_ui" => "Web rendering, interaction, and UI craft",
        "api_protocol" => "HTTP, RPC, and API contracts",
        "security" => "Auth, crypto, and defensive coding",
        "testing_quality" => "Test design, doubles, and quality gates",
        "distributed_consensus" => "Consensus, replication, and quorum",
        "ai_agents" => "LLM systems, RAG, agents, and eval",
        "devops_sre" => "Platform engineering, GitOps, and SRE",
        "refactoring" => "Named Fowler refactorings",
        "system_design_product" => "Product-scale system design",
        "network_os" => "Transport, kernel, and isolation techniques",
        "performance" => "Runtime, memory, and GPU performance",
        "networking_game" => "Realtime and game-netcode techniques",
        "concurrency" => "Locks, atomics, and memory-order techniques",
        _ => "Software technique",
    }
}

pub fn domain_counts() -> Vec<(String, usize, &'static str)> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for t in &technique_catalog().techniques {
        *counts.entry(t.domain.clone()).or_insert(0) += 1;
    }
    counts
        .into_iter()
        .map(|(domain, n)| {
            let purpose = domain_purpose(&domain);
            (domain, n, purpose)
        })
        .collect()
}

pub fn find_title_case_insensitive(title: &str) -> Option<&'static Technique> {
    let needle = title.to_ascii_lowercase();
    technique_catalog()
        .techniques
        .iter()
        .find(|t| t.title.eq_ignore_ascii_case(&needle))
}

/// Tokenise a phrase for overlap scoring. Keeps short stack tokens (`ui`, `go`).
pub fn tokenize(s: &str) -> Vec<String> {
    s.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty())
        .filter(|t| !is_stop(t))
        .filter(|t| t.len() >= 2)
        .map(|t| t.to_string())
        .collect()
}

fn is_stop(t: &str) -> bool {
    matches!(
        t,
        "a" | "an"
            | "the"
            | "of"
            | "in"
            | "on"
            | "to"
            | "for"
            | "and"
            | "or"
            | "with"
            | "by"
            | "from"
            | "at"
            | "as"
            | "is"
            | "it"
            | "its"
            | "vs"
            | "via"
            | "into"
            | "onto"
            | "over"
            | "this"
            | "that"
            | "your"
            | "our"
            | "my"
            | "be"
            | "are"
            | "was"
            | "were"
            | "do"
            | "does"
            | "did"
            | "not"
            | "no"
            | "if"
            | "then"
            | "else"
            | "when"
            | "how"
            | "what"
            | "why"
            | "who"
            | "which"
            | "than"
            | "so"
            | "such"
            | "per"
            | "use"
            | "using"
            | "used"
            | "we"
            | "i"
    )
}

/// Filter the catalog by optional domain and free-text query.
pub fn match_techniques(query: &str, domain: Option<&str>, limit: usize) -> Vec<RankedTechnique> {
    let catalog = technique_catalog();
    let q = query.trim();
    let q_l = q.to_ascii_lowercase();
    let q_tokens = tokenize(q);
    let domain_l = domain
        .map(|d| d.trim().to_ascii_lowercase())
        .filter(|d| !d.is_empty());

    let mut ranked: Vec<RankedTechnique> = catalog
        .techniques
        .iter()
        .filter(|t| {
            domain_l
                .as_ref()
                .map(|d| t.domain.eq_ignore_ascii_case(d))
                .unwrap_or(true)
        })
        .filter_map(|t| {
            let score = title_query_score(t, &q_l, &q_tokens);
            if q.is_empty() {
                Some(RankedTechnique::from_technique(t, 1, "catalog listing"))
            } else if score > 0 {
                Some(RankedTechnique::from_technique(
                    t,
                    score,
                    overlap_why(t, &q_tokens),
                ))
            } else {
                None
            }
        })
        .collect();
    ranked.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.id.cmp(&b.id)));
    ranked.truncate(limit.max(1));
    ranked
}

fn title_query_score(t: &Technique, q_l: &str, q_tokens: &[String]) -> i32 {
    let title_l = t.title.to_ascii_lowercase();
    let mut score = 0;
    if !q_l.is_empty() && title_l == *q_l {
        score += 80;
    } else if !q_l.is_empty() && title_l.contains(q_l) {
        score += 40 + q_l.len().min(20) as i32;
    } else if !q_l.is_empty() && q_l.contains(&title_l) && title_l.len() >= 4 {
        score += 50 + title_l.len().min(24) as i32;
    }
    let title_tokens = tokenize(&t.title);
    if !title_tokens.is_empty() && !q_tokens.is_empty() {
        let overlap = title_tokens
            .iter()
            .filter(|tok| q_tokens.iter().any(|q| q == *tok))
            .count();
        if overlap > 0 {
            score += (overlap as i32) * 10;
            if overlap == title_tokens.len() {
                score += 15;
            }
        }
    }
    if t.domain.eq_ignore_ascii_case(q_l) {
        score += 8;
    }
    score
}

fn overlap_why(t: &Technique, q_tokens: &[String]) -> String {
    let title_tokens = tokenize(&t.title);
    let hit: Vec<&str> = title_tokens
        .iter()
        .filter(|tok| q_tokens.iter().any(|q| q == *tok))
        .map(|s| s.as_str())
        .collect();
    if hit.is_empty() {
        format!("title or domain matches query ({})", t.domain)
    } else {
        format!("token overlap: {}", hit.join(", "))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RankedTechnique {
    pub id: u32,
    pub title: String,
    pub domain: String,
    pub score: i32,
    pub why: String,
}

impl RankedTechnique {
    pub fn from_technique(t: &Technique, score: i32, why: impl Into<String>) -> Self {
        Self {
            id: t.id,
            title: t.title.clone(),
            domain: t.domain.clone(),
            score,
            why: why.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_one_thousand_titles() {
        let c = technique_catalog();
        assert_eq!(c.count, c.techniques.len());
        assert!(c.count >= 1000);
        assert!(find_title_case_insensitive("Circuit Breaker").is_some());
        assert!(find_title_case_insensitive("You Aren't Gonna Need It").is_some());
        assert!(find_title_case_insensitive("Retrieval-Augmented Generation").is_some());
        assert!(find_title_case_insensitive("Model Context Protocol").is_some());
        assert!(find_title_case_insensitive("Team Topologies").is_some());
        assert!(find_title_case_insensitive("Passkeys").is_some());
    }

    #[test]
    fn match_prefers_exact_title() {
        let hits = match_techniques("Circuit Breaker", None, 5);
        assert_eq!(hits[0].title, "Circuit Breaker");
        assert!(hits[0].score >= 80);
    }
}
