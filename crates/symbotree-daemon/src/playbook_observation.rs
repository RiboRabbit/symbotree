//! AGENT-3743 — parked observation JSONL + ecc2-shaped eval for *future* playbook pins.
//!
//! WORLD-4010 §3.9 / §3.16 / §7: ECC instinct YAML (`trigger`, `confidence`,
//! `domain`, `scope`, `evidence`) is the schema of a parked observation, not a
//! runtime. ecc2 harness-eval contributes digest address, unique seeds,
//! min-samples, mean-ΔJ, win-rate, trigger-immutable rows, and rollback of the
//! active pointer. This is a rebin (in-memory + JSONL), not a port of ecc2
//! SQLite/TUI.
//!
//! Fluency `PLAYBOOKS` stay a frozen calibrated catalog (`|P|≤32`, maturity pin,
//! `j_weights_frozen`). Observations never enter `select_playbook` / Ĵ / Q on
//! the compile hot path. Promotion is human + Cal via AGENT-3722, opt-in only
//! when `SYMBOTREE_MISSION_Q_LOAD=1` **and** Cal passes. CI stays fail-closed.
//!
//! `mcp_tools_new=0`. No 21st playbook. No SGD. No maturity-pin rewrite.

use crate::mission_compiler::playbook_catalog_len;
use crate::mission_q;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub const TICKET: &str = "AGENT-3743";
pub const EPIC: &str = "AGENT-3700";
pub const OBSERVATION_FIXTURE_REL: &str =
    "docs/project-files/16-agent-fluency/AGENT-3743-observation-fixture-corpus.jsonl";
pub const EVAL_SAMPLE_FIXTURE_REL: &str =
    "docs/project-files/16-agent-fluency/AGENT-3743-eval-fixture-samples.jsonl";
pub const OBSERVATION_SCHEMA_REL: &str =
    "docs/project-files/16-agent-fluency/AGENT-3743-observation-schema.json";
/// sha256("AGENT-3743-fixture-project") — fixture project-hash, not a live git remote.
pub const FIXTURE_PROJECT_HASH: &str =
    "b25d766f673cef8df78fcd0a8218c86a093012e09c88dadaad7878d3c7cbe925";
/// Compact canonical candidate JSON (sorted keys) SHA-256 for the parked example.
pub const PARKED_CANDIDATE_DIGEST: &str =
    "c28ac4b89a76f486d9f34a776c75c72b196891a00f652d3ce9aa277153d96338";
pub const MIN_SAMPLES: usize = 8;
pub const MIN_MEAN_DELTA_J: f64 = 0.0;
pub const MIN_WIN_RATE: f64 = 0.55;
pub const CONFIDENCE_MIN: f64 = 0.3;
pub const CONFIDENCE_MAX: f64 = 0.9;

pub const REFUSE_Q_LOAD_OFF: &str = "mission_q_load_off";
pub const REFUSE_CAL: &str = "mission_q_cal_refuse";
pub const REFUSE_MIN_SAMPLES: &str = "min_samples_unmet";
pub const REFUSE_DUP_SEED: &str = "duplicate_seed";
pub const REFUSE_MEAN_DELTA: &str = "mean_delta_j_unmet";
pub const REFUSE_WIN_RATE: &str = "win_rate_unmet";
pub const REFUSE_CATALOG_WRITE: &str = "catalog_write_forbidden";
pub const REFUSE_IMMUTABLE: &str = "immutable_row";
pub const REFUSE_SCHEMA: &str = "row_schema_invalid";
pub const REFUSE_PROJECT_SCOPE: &str = "project_hash_mismatch";
pub const REFUSE_HEALTH: &str = "health_failed_rollback";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Observation {
    pub ticket: String,
    pub project_hash: String,
    pub seed: String,
    pub trigger: String,
    pub confidence: f64,
    pub domain: String,
    pub scope: String,
    pub evidence: String,
}

#[derive(Clone, Debug, Default)]
pub struct ObservationLog {
    pub project_hash: String,
    rows: Vec<Observation>,
}

impl ObservationLog {
    pub fn rows(&self) -> &[Observation] {
        &self.rows
    }

    pub fn parse_jsonl(text: &str) -> Result<Self, &'static str> {
        let mut rows = Vec::new();
        let mut project_hash = String::new();
        for (i, line) in text.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let v: Value = serde_json::from_str(trimmed).map_err(|_| REFUSE_SCHEMA)?;
            let obs = observation_from_value(&v)?;
            if i == 0 || project_hash.is_empty() {
                project_hash = obs.project_hash.clone();
            } else if obs.project_hash != project_hash {
                return Err(REFUSE_PROJECT_SCOPE);
            }
            rows.push(obs);
        }
        Ok(Self { project_hash, rows })
    }

    pub fn append(&mut self, obs: Observation) -> Result<(), &'static str> {
        validate_observation(&obs)?;
        if !self.project_hash.is_empty() && obs.project_hash != self.project_hash {
            return Err(REFUSE_PROJECT_SCOPE);
        }
        if self.rows.iter().any(|r| r.seed == obs.seed) {
            return Err(REFUSE_DUP_SEED);
        }
        if self.project_hash.is_empty() {
            self.project_hash = obs.project_hash.clone();
        }
        self.rows.push(obs);
        Ok(())
    }

    /// Append-only: existing JSONL rows are trigger-immutable (ecc2 analog).
    pub fn try_rewrite(&self, _idx: usize, _obs: &Observation) -> Result<(), &'static str> {
        Err(REFUSE_IMMUTABLE)
    }
}

fn observation_from_value(v: &Value) -> Result<Observation, &'static str> {
    let obs = Observation {
        ticket: req_str(v, "ticket")?,
        project_hash: req_str(v, "project_hash")?,
        seed: req_str(v, "seed")?,
        trigger: req_str(v, "trigger")?,
        confidence: v
            .get("confidence")
            .and_then(Value::as_f64)
            .ok_or(REFUSE_SCHEMA)?,
        domain: req_str(v, "domain")?,
        scope: req_str(v, "scope")?,
        evidence: req_str(v, "evidence")?,
    };
    validate_observation(&obs)?;
    Ok(obs)
}

fn req_str(v: &Value, key: &str) -> Result<String, &'static str> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|s| !s.is_empty())
        .ok_or(REFUSE_SCHEMA)
}

fn validate_observation(obs: &Observation) -> Result<(), &'static str> {
    if obs.ticket != TICKET {
        return Err(REFUSE_SCHEMA);
    }
    if obs.trigger.is_empty()
        || obs.domain.is_empty()
        || obs.evidence.is_empty()
        || obs.seed.is_empty()
        || obs.project_hash.is_empty()
    {
        return Err(REFUSE_SCHEMA);
    }
    if obs.confidence < CONFIDENCE_MIN || obs.confidence > CONFIDENCE_MAX {
        return Err(REFUSE_SCHEMA);
    }
    match obs.scope.as_str() {
        "project" | "team" => Ok(()),
        _ => Err(REFUSE_SCHEMA),
    }
}

/// Observations are not playbooks. A deliberate catalog write always fails.
pub fn apply_observation_to_playbooks(_obs: &Observation) -> Result<(), &'static str> {
    Err(REFUSE_CATALOG_WRITE)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CandidatePlaybook {
    pub id: String,
    pub j_hat: f64,
    pub body_steps: Vec<String>,
    pub stop_when: String,
    pub refuse_if: Vec<String>,
    pub ticket: String,
    pub maturity: String,
}

impl CandidatePlaybook {
    pub fn parked_example() -> Self {
        Self {
            id: "parked_candidate".into(),
            j_hat: 240.0,
            body_steps: vec!["LOC".into(), "READ".into()],
            stop_when: "reuse query then pack comprehend".into(),
            refuse_if: vec!["pack_context mode=land".into()],
            ticket: TICKET.into(),
            maturity: "candidate".into(),
        }
    }
}

/// Canonical compact JSON with sorted object keys (ecc2 digest address).
pub fn canonical_candidate_json(candidate: &CandidatePlaybook) -> String {
    let mut obj = Map::new();
    obj.insert("body_steps".into(), json!(candidate.body_steps.to_vec()));
    obj.insert("id".into(), json!(candidate.id));
    obj.insert("j_hat".into(), json!(candidate.j_hat));
    obj.insert("maturity".into(), json!(candidate.maturity));
    obj.insert("refuse_if".into(), json!(candidate.refuse_if));
    obj.insert("stop_when".into(), json!(candidate.stop_when));
    obj.insert("ticket".into(), json!(candidate.ticket));
    serde_json::to_string(&Value::Object(obj)).expect("canonical candidate json")
}

pub fn candidate_digest(candidate: &CandidatePlaybook) -> String {
    digest_canonical(&canonical_candidate_json(candidate))
}

pub fn digest_canonical(canonical_json: &str) -> String {
    hex::encode(Sha256::digest(canonical_json.as_bytes()))
}

#[derive(Clone, Debug)]
pub struct EvalSample {
    pub seed: String,
    pub delta_j: f64,
    pub win: bool,
}

#[derive(Clone, Debug)]
pub struct EvalPins {
    pub q_load: bool,
    pub cal_ok: bool,
}

impl EvalPins {
    /// CI / default runtime: Q-load off. Cal is independent; both must pass to promote.
    pub fn from_env(root: &Path) -> Self {
        Self {
            q_load: mission_q::mission_q_load_enabled(),
            cal_ok: mission_q::cal_floors_ok(root),
        }
    }

    pub fn fail_closed() -> Self {
        Self {
            q_load: false,
            cal_ok: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct EvalGates {
    pub min_samples: usize,
    pub min_mean_delta_j: f64,
    pub min_win_rate: f64,
}

impl Default for EvalGates {
    fn default() -> Self {
        Self {
            min_samples: MIN_SAMPLES,
            min_mean_delta_j: MIN_MEAN_DELTA_J,
            min_win_rate: MIN_WIN_RATE,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PromoteReport {
    pub promoted: bool,
    pub refuse_code: Option<&'static str>,
    pub digest: Option<String>,
    pub active_pointer: Option<String>,
    pub previous_pointer: Option<String>,
    pub n_samples: usize,
    pub n_unique_seeds: usize,
    pub mean_delta_j: f64,
    pub win_rate: f64,
    pub catalog_len: usize,
    pub mcp_tools_new: u32,
    pub rolled_back: bool,
}

impl PromoteReport {
    fn refuse(code: &'static str, harness: &HarnessEval, n: usize, mean: f64, win: f64) -> Self {
        Self {
            promoted: false,
            refuse_code: Some(code),
            digest: None,
            active_pointer: harness.active_pointer.clone(),
            previous_pointer: harness.previous_pointer.clone(),
            n_samples: n,
            n_unique_seeds: harness.seed_set.len(),
            mean_delta_j: mean,
            win_rate: win,
            catalog_len: playbook_catalog_len(),
            mcp_tools_new: 0,
            rolled_back: false,
        }
    }
}

/// In-memory ecc2-shaped harness: digest-addressed candidates, immutable rows, pointer + rollback.
#[derive(Clone, Debug, Default)]
pub struct HarnessEval {
    candidates: BTreeMap<String, String>,
    eval_rows: Vec<Value>,
    audit_rows: Vec<Value>,
    samples: Vec<EvalSample>,
    seed_set: BTreeSet<String>,
    active_pointer: Option<String>,
    previous_pointer: Option<String>,
}

impl HarnessEval {
    pub fn active_pointer(&self) -> Option<&str> {
        self.active_pointer.as_deref()
    }

    pub fn previous_pointer(&self) -> Option<&str> {
        self.previous_pointer.as_deref()
    }

    pub fn insert_candidate(
        &mut self,
        candidate: &CandidatePlaybook,
    ) -> Result<String, &'static str> {
        let canonical = canonical_candidate_json(candidate);
        let digest = digest_canonical(&canonical);
        if let Some(existing) = self.candidates.get(&digest) {
            if existing != &canonical {
                return Err(REFUSE_IMMUTABLE);
            }
            return Ok(digest);
        }
        // Same id with a different body is a new digest; colliding digest with different bytes is refuse above.
        self.candidates.insert(digest.clone(), canonical);
        Ok(digest)
    }

    /// Trigger-immutable: candidate / eval / audit rows cannot be rewritten in place.
    pub fn try_rewrite_candidate(
        &self,
        _digest: &str,
        _new_json: &str,
    ) -> Result<(), &'static str> {
        Err(REFUSE_IMMUTABLE)
    }

    pub fn try_rewrite_eval_row(&self, _idx: usize, _row: &Value) -> Result<(), &'static str> {
        Err(REFUSE_IMMUTABLE)
    }

    pub fn try_rewrite_audit_row(&self, _idx: usize, _row: &Value) -> Result<(), &'static str> {
        Err(REFUSE_IMMUTABLE)
    }

    pub fn add_sample(&mut self, sample: EvalSample) -> Result<(), &'static str> {
        if sample.seed.is_empty() {
            return Err(REFUSE_SCHEMA);
        }
        if !self.seed_set.insert(sample.seed.clone()) {
            return Err(REFUSE_DUP_SEED);
        }
        self.samples.push(sample);
        Ok(())
    }

    pub fn stats(&self) -> (usize, f64, f64) {
        let n = self.samples.len();
        if n == 0 {
            return (0, 0.0, 0.0);
        }
        let mean = self.samples.iter().map(|s| s.delta_j).sum::<f64>() / n as f64;
        let wins = self.samples.iter().filter(|s| s.win).count();
        let win_rate = wins as f64 / n as f64;
        (n, mean, win_rate)
    }

    /// Promote the *eval pointer* only. Never writes `PLAYBOOKS`.
    pub fn maybe_promote(
        &mut self,
        digest: &str,
        pins: &EvalPins,
        gates: &EvalGates,
    ) -> PromoteReport {
        let (n, mean, win) = self.stats();
        if !pins.q_load {
            return PromoteReport::refuse(REFUSE_Q_LOAD_OFF, self, n, mean, win);
        }
        if !pins.cal_ok {
            return PromoteReport::refuse(REFUSE_CAL, self, n, mean, win);
        }
        if !self.candidates.contains_key(digest) {
            return PromoteReport::refuse(REFUSE_SCHEMA, self, n, mean, win);
        }
        if n < gates.min_samples {
            return PromoteReport::refuse(REFUSE_MIN_SAMPLES, self, n, mean, win);
        }
        if mean < gates.min_mean_delta_j {
            return PromoteReport::refuse(REFUSE_MEAN_DELTA, self, n, mean, win);
        }
        if win < gates.min_win_rate {
            return PromoteReport::refuse(REFUSE_WIN_RATE, self, n, mean, win);
        }
        self.previous_pointer = self.active_pointer.clone();
        self.active_pointer = Some(digest.to_string());
        let eval_row = json!({
            "digest": digest,
            "n_samples": n,
            "n_unique_seeds": self.seed_set.len(),
            "mean_delta_j": mean,
            "win_rate": win,
            "ticket": TICKET,
        });
        self.eval_rows.push(eval_row.clone());
        self.audit_rows.push(json!({
            "event": "pointer_set",
            "digest": digest,
            "previous": self.previous_pointer,
            "ticket": TICKET,
        }));
        PromoteReport {
            promoted: true,
            refuse_code: None,
            digest: Some(digest.to_string()),
            active_pointer: self.active_pointer.clone(),
            previous_pointer: self.previous_pointer.clone(),
            n_samples: n,
            n_unique_seeds: self.seed_set.len(),
            mean_delta_j: mean,
            win_rate: win,
            catalog_len: playbook_catalog_len(),
            mcp_tools_new: 0,
            rolled_back: false,
        }
    }

    /// Failed health / failed Cal after a pin restores the prior pointer.
    pub fn rollback_on_failed_health(&mut self) -> PromoteReport {
        let previous = self.previous_pointer.clone();
        let dropped = self.active_pointer.clone();
        self.active_pointer = previous.clone();
        self.previous_pointer = None;
        self.audit_rows.push(json!({
            "event": "rollback",
            "dropped": dropped,
            "restored": previous,
            "ticket": TICKET,
        }));
        let (n, mean, win) = self.stats();
        PromoteReport {
            promoted: false,
            refuse_code: Some(REFUSE_HEALTH),
            digest: dropped,
            active_pointer: self.active_pointer.clone(),
            previous_pointer: None,
            n_samples: n,
            n_unique_seeds: self.seed_set.len(),
            mean_delta_j: mean,
            win_rate: win,
            catalog_len: playbook_catalog_len(),
            mcp_tools_new: 0,
            rolled_back: true,
        }
    }
}

pub fn load_eval_samples(text: &str) -> Result<Vec<EvalSample>, &'static str> {
    let mut out = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let v: Value = serde_json::from_str(trimmed).map_err(|_| REFUSE_SCHEMA)?;
        let seed = req_str(&v, "seed")?;
        let delta_j = v
            .get("delta_j")
            .and_then(Value::as_f64)
            .ok_or(REFUSE_SCHEMA)?;
        let win = v.get("win").and_then(Value::as_bool).ok_or(REFUSE_SCHEMA)?;
        out.push(EvalSample { seed, delta_j, win });
    }
    Ok(out)
}

pub fn repo_root_from_daemon() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::allowlist::AUTONOMY_EDGE_TOOLS;
    use crate::mcp::mcp_tools;
    use crate::mission_compiler::{
        compile_mission, playbook_fingerprints_match_sidecar, MissionGoal, ToolCall,
        MATURITY_CONTENT_HASH_PIN, MATURITY_SHA256_PIN, MAX_PLAYBOOKS, PHASE_BOUNDARY_COMPACT_HINT,
        PLAYBOOKS_FINGERPRINT_SIDECAR_REL,
    };
    use crate::mission_q::MISSION_Q_LOAD_FLAG;

    fn fixture_text(rel: &str) -> String {
        std::fs::read_to_string(repo_root_from_daemon().join(rel)).unwrap_or_default()
    }

    fn healthy_samples() -> Vec<EvalSample> {
        load_eval_samples(&fixture_text(EVAL_SAMPLE_FIXTURE_REL)).expect("eval fixture")
    }

    fn loaded_eval() -> (HarnessEval, String) {
        let mut harness = HarnessEval::default();
        let candidate = CandidatePlaybook::parked_example();
        let digest = harness.insert_candidate(&candidate).expect("insert");
        for s in healthy_samples() {
            harness.add_sample(s).expect("unique seeds");
        }
        (harness, digest)
    }

    #[test]
    fn fluency_3743_catalog_size_and_mcp_tools_new() {
        assert!(playbook_catalog_len() <= MAX_PLAYBOOKS);
        assert_eq!(playbook_catalog_len(), 20);
        assert_eq!(mcp_tools().len(), 17);
        assert!(!mcp_tools().iter().any(|t| t.name == "god_nodes"));
        assert!(!mcp_tools().iter().any(|t| t.name == "query_graph"));
        assert!(!AUTONOMY_EDGE_TOOLS.contains(&"god_nodes"));
        assert_eq!(AUTONOMY_EDGE_TOOLS.len(), 8);
    }

    #[test]
    fn fluency_3743_sidecar_still_matches() {
        let path = repo_root_from_daemon().join(PLAYBOOKS_FINGERPRINT_SIDECAR_REL);
        let want = std::fs::read_to_string(&path).unwrap();
        let committed: Value = serde_json::from_str(&want).unwrap();
        assert!(playbook_fingerprints_match_sidecar(&committed));
        assert_eq!(committed["catalog_size"], 20);
        assert_eq!(committed["ticket"], "AGENT-3742");
    }

    #[test]
    fn fluency_3743_observation_fixture_schema() {
        let log = ObservationLog::parse_jsonl(&fixture_text(OBSERVATION_FIXTURE_REL)).unwrap();
        assert_eq!(log.project_hash, FIXTURE_PROJECT_HASH);
        assert!(log.rows().len() >= 3);
        let mut seeds = BTreeSet::new();
        for row in log.rows() {
            assert_eq!(row.ticket, TICKET);
            assert_eq!(row.project_hash, FIXTURE_PROJECT_HASH);
            assert!(seeds.insert(row.seed.clone()));
            assert!(!row.trigger.is_empty());
            assert!((CONFIDENCE_MIN..=CONFIDENCE_MAX).contains(&row.confidence));
            assert!(row.scope == "project" || row.scope == "team");
        }
    }

    #[test]
    fn fluency_3743_observations_do_not_change_playbook_id() {
        let log = ObservationLog::parse_jsonl(&fixture_text(OBSERVATION_FIXTURE_REL)).unwrap();
        assert_eq!(
            apply_observation_to_playbooks(&log.rows()[0]),
            Err(REFUSE_CATALOG_WRITE)
        );
        assert_eq!(playbook_catalog_len(), 20);
        let job_a = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert_eq!(job_a.playbook_id, Some("locate_edit_known_symbol"));
        assert_eq!(job_a.next_calls[0].tool, "query_ast_node");
        assert_eq!(job_a.next_calls[1].tool, "pack_context");
        assert_eq!(
            job_a.next_calls[1]
                .arguments
                .get("mode")
                .and_then(Value::as_str),
            Some("edit")
        );
        assert!(!job_a.q.q_tiebreak_applied);
        assert_eq!(job_a.mcp_tools_new, 0);
        assert_eq!(job_a.maturity_sha256_pin, MATURITY_SHA256_PIN);
        assert_eq!(
            job_a.to_json()["maturity_pin_content_hash"],
            MATURITY_CONTENT_HASH_PIN
        );
    }

    #[test]
    fn fluency_3743_rails_unchanged() {
        let mut_r = compile_mission(&MissionGoal {
            goal: "apply parameterized_query template".into(),
            ..Default::default()
        });
        assert_eq!(mut_r.playbook_id, Some("mutate_via_template"));
        assert_eq!(mut_r.next_calls[0].tool, "query_ast_node");
        assert!(!mut_r.land_emitted);

        let pony = compile_mission(&MissionGoal {
            goal: "implement AGENT-3743 observation JSONL".into(),
            ..Default::default()
        });
        assert_eq!(pony.playbook_id, Some("ponytail_implement"));
        assert_eq!(pony.next_calls[0].tool, "query_ast_node");
        assert_eq!(pony.next_calls[1].tool, "pack_context");
        assert_eq!(
            pony.next_calls[1]
                .arguments
                .get("mode")
                .and_then(Value::as_str),
            Some("comprehend")
        );
        assert!(!pony.land_emitted);

        let council = compile_mission(&MissionGoal {
            goal: "how should we architect the next fluency rail".into(),
            ..Default::default()
        });
        assert_eq!(council.playbook_id, Some("council_design"));
        assert!(!council.land_emitted);

        let connect = compile_mission(&MissionGoal {
            goal: "how does foo connect to bar".into(),
            ..Default::default()
        });
        assert_eq!(connect.playbook_id, Some("world_navigate"));
        assert_eq!(connect.next_calls.len(), 3);
        assert_eq!(connect.next_calls[0].tool, "query_ast_node");
        assert_eq!(connect.next_calls[1].tool, "query_ast_node");
        assert_eq!(connect.next_calls[2].tool, "pack_context");
        assert_eq!(
            connect.next_calls[2]
                .arguments
                .get("mode")
                .and_then(Value::as_str),
            Some("travel")
        );
        assert!(!connect.q.q_tiebreak_applied);
    }

    #[test]
    fn fluency_3743_done_without_meters_still_stop() {
        let compiler = "crates/symbotree-daemon/src/mission_compiler.rs";
        let done = compile_mission(&MissionGoal {
            goal: "how should we architect the next fluency rail".into(),
            last_call: Some(ToolCall {
                tool: "pack_context".into(),
                arguments: json!({
                    "mode": "comprehend",
                    "path": compiler,
                    "note": "AGENT-3721 council_design: Design pack; never land; never execute_ast_surgery. Upgrade path = ponytail_implement / Job A after a new implement/edit goal."
                }),
            }),
            last_reply: Some(json!({
                "tool": "pack_context",
                "mode": "comprehend",
                "ok": true,
                "path": compiler,
                "clamped": false,
                "context_loss": false
            })),
            ..Default::default()
        });
        assert_eq!(done.continuation_kind, Some("done"));
        assert_eq!(
            done.to_json()["face"]["next_move_plain"],
            "Stop. No next tool call."
        );
        assert!(!done.to_json()["face"]["next_move_plain"]
            .as_str()
            .unwrap()
            .contains(PHASE_BOUNDARY_COMPACT_HINT));

        let hot = compile_mission(&MissionGoal {
            goal: "how should we architect the next fluency rail".into(),
            last_call: Some(ToolCall {
                tool: "pack_context".into(),
                arguments: json!({
                    "mode": "comprehend",
                    "path": compiler,
                    "note": "AGENT-3721 council_design: Design pack; never land; never execute_ast_surgery. Upgrade path = ponytail_implement / Job A after a new implement/edit goal."
                }),
            }),
            last_reply: Some(json!({
                "tool": "pack_context",
                "mode": "comprehend",
                "ok": true,
                "path": compiler,
                "clamped": false,
                "context_loss": false,
                "tokens_per_goal": 1436,
                "would_have_raw_tokens": 56987
            })),
            ..Default::default()
        });
        let next = hot.to_json()["face"]["next_move_plain"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(next.starts_with("Stop. No next tool call."), "{next}");
        assert!(next.contains(PHASE_BOUNDARY_COMPACT_HINT), "{next}");
    }

    #[test]
    fn fluency_3743_candidate_digest_lockstep() {
        let c = CandidatePlaybook::parked_example();
        assert_eq!(candidate_digest(&c), PARKED_CANDIDATE_DIGEST);
        let canonical = canonical_candidate_json(&c);
        assert!(canonical.starts_with('{'));
        assert!(!canonical.contains(": "), "{canonical}");
    }

    #[test]
    fn fluency_3743_eval_refuses_q_load_off_and_cal_fail_and_min_samples() {
        let (mut harness, digest) = loaded_eval();
        let off = harness.maybe_promote(&digest, &EvalPins::fail_closed(), &EvalGates::default());
        assert!(!off.promoted);
        assert_eq!(off.refuse_code, Some(REFUSE_Q_LOAD_OFF));
        assert_eq!(harness.active_pointer(), None);
        assert_eq!(playbook_catalog_len(), 20);

        let cal = harness.maybe_promote(
            &digest,
            &EvalPins {
                q_load: true,
                cal_ok: false,
            },
            &EvalGates::default(),
        );
        assert!(!cal.promoted);
        assert_eq!(cal.refuse_code, Some(REFUSE_CAL));

        let mut short = HarnessEval::default();
        let d = short
            .insert_candidate(&CandidatePlaybook::parked_example())
            .unwrap();
        short
            .add_sample(EvalSample {
                seed: "only-one".into(),
                delta_j: 10.0,
                win: true,
            })
            .unwrap();
        let mins = short.maybe_promote(
            &d,
            &EvalPins {
                q_load: true,
                cal_ok: true,
            },
            &EvalGates::default(),
        );
        assert!(!mins.promoted);
        assert_eq!(mins.refuse_code, Some(REFUSE_MIN_SAMPLES));
        assert_eq!(short.active_pointer(), None);
    }

    #[test]
    fn fluency_3743_eval_default_env_is_fail_closed() {
        assert!(
            std::env::var(MISSION_Q_LOAD_FLAG)
                .ok()
                .filter(|v| v.trim() == "1")
                .is_none(),
            "CI must not set SYMBOTREE_MISSION_Q_LOAD=1"
        );
        let pins = EvalPins::from_env(&repo_root_from_daemon());
        assert!(!pins.q_load);
        let (mut harness, digest) = loaded_eval();
        let report = harness.maybe_promote(&digest, &pins, &EvalGates::default());
        assert!(!report.promoted);
        assert_eq!(report.refuse_code, Some(REFUSE_Q_LOAD_OFF));
        assert_eq!(playbook_catalog_len(), 20);
    }

    #[test]
    fn fluency_3743_pointer_promote_does_not_write_catalog_then_rollback() {
        let (mut harness, digest_a) = loaded_eval();
        let pins = EvalPins {
            q_load: true,
            cal_ok: true,
        };
        let report = harness.maybe_promote(&digest_a, &pins, &EvalGates::default());
        assert!(report.promoted, "{:?}", report.refuse_code);
        assert_eq!(report.active_pointer.as_deref(), Some(digest_a.as_str()));
        assert_eq!(report.catalog_len, 20);
        assert_eq!(report.mcp_tools_new, 0);
        assert_eq!(playbook_catalog_len(), 20);
        assert_eq!(
            apply_observation_to_playbooks(
                &ObservationLog::parse_jsonl(&fixture_text(OBSERVATION_FIXTURE_REL))
                    .unwrap()
                    .rows()[0]
            ),
            Err(REFUSE_CATALOG_WRITE)
        );
        let mut b = CandidatePlaybook::parked_example();
        b.id = "parked_candidate_b".into();
        let digest_b = harness.insert_candidate(&b).expect("candidate b");
        assert_ne!(digest_a, digest_b);
        let report_b = harness.maybe_promote(&digest_b, &pins, &EvalGates::default());
        assert!(report_b.promoted, "{:?}", report_b.refuse_code);
        assert_eq!(harness.active_pointer(), Some(digest_b.as_str()));
        assert_eq!(harness.previous_pointer(), Some(digest_a.as_str()));
        let rb = harness.rollback_on_failed_health();
        assert!(rb.rolled_back);
        assert_eq!(rb.refuse_code, Some(REFUSE_HEALTH));
        assert_eq!(harness.active_pointer(), Some(digest_a.as_str()));
        assert_eq!(rb.digest.as_deref(), Some(digest_b.as_str()));
        assert_eq!(playbook_catalog_len(), 20);
        let job_a = compile_mission(&MissionGoal {
            goal: "edit allowlist.rs::from_names".into(),
            ..Default::default()
        });
        assert_eq!(job_a.playbook_id, Some("locate_edit_known_symbol"));
        assert!(!job_a.q.q_tiebreak_applied);
    }

    #[test]
    fn fluency_3743_immutable_rows_and_unique_seeds() {
        let (harness, digest) = loaded_eval();
        assert_eq!(
            harness.try_rewrite_candidate(&digest, "{\"id\":\"nope\"}"),
            Err(REFUSE_IMMUTABLE)
        );
        assert_eq!(
            harness.try_rewrite_eval_row(0, &json!({"tamper": true})),
            Err(REFUSE_IMMUTABLE)
        );
        let mut harness = harness;
        let dup = harness.add_sample(EvalSample {
            seed: "s1".into(),
            delta_j: 1.0,
            win: true,
        });
        assert_eq!(dup, Err(REFUSE_DUP_SEED));
        let mut log = ObservationLog::parse_jsonl(&fixture_text(OBSERVATION_FIXTURE_REL)).unwrap();
        assert_eq!(
            log.try_rewrite(0, &log.rows()[0].clone()),
            Err(REFUSE_IMMUTABLE)
        );
        let extra = Observation {
            ticket: TICKET.into(),
            project_hash: FIXTURE_PROJECT_HASH.into(),
            seed: "fresh-seed".into(),
            trigger: "when compiling a parked observation".into(),
            confidence: 0.4,
            domain: "fluency".into(),
            scope: "project".into(),
            evidence: "append-only log accepts a new unique seed".into(),
        };
        log.append(extra).unwrap();
    }

    #[test]
    fn fluency_3743_mean_delta_and_win_rate_gates() {
        let mut harness = HarnessEval::default();
        let d = harness
            .insert_candidate(&CandidatePlaybook::parked_example())
            .unwrap();
        for i in 0..8 {
            harness
                .add_sample(EvalSample {
                    seed: format!("bad-{i}"),
                    delta_j: -5.0,
                    win: false,
                })
                .unwrap();
        }
        let pins = EvalPins {
            q_load: true,
            cal_ok: true,
        };
        let mean = harness.maybe_promote(&d, &pins, &EvalGates::default());
        assert!(!mean.promoted);
        assert_eq!(mean.refuse_code, Some(REFUSE_MEAN_DELTA));

        let mut eval2 = HarnessEval::default();
        let d2 = eval2
            .insert_candidate(&CandidatePlaybook::parked_example())
            .unwrap();
        for i in 0..8 {
            eval2
                .add_sample(EvalSample {
                    seed: format!("winlow-{i}"),
                    delta_j: 1.0,
                    win: i == 0,
                })
                .unwrap();
        }
        let wr = eval2.maybe_promote(&d2, &pins, &EvalGates::default());
        assert!(!wr.promoted);
        assert_eq!(wr.refuse_code, Some(REFUSE_WIN_RATE));
    }
}
