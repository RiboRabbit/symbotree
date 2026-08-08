//! CTXPACK-2002: a real-repository measurement baseline, beside the frozen one.
//!
//! Every number CTXPACK-1800..1900 published is measured on
//! `samples/benchmark/` — ten synthetic STREAM-304 fixtures built from repeated
//! near-identical blocks (`orphan_helper_N` / `core_util_N` / `risk_check_N` /
//! `order_execute_N`) — and nothing in the repository said so. This module
//! measures the same `pack_context` path over the repository's **own** code and
//! records the distribution, so the published numbers finally say which corpus
//! they came from.
//!
//! # What the two corpora evidence
//!
//! Real first-party code compresses **better** than the synthetic suite, not
//! worse: the fixtures are already dense with control flow, so the percentile
//! cutoff has little boilerplate to drop, while real files carry imports,
//! derives, error enums and test modules that strip cleanly. So for *this
//! repository's own code* the synthetic suite is a **lower** bound. Neither
//! corpus is evidence about a third-party repository.
//!
//! # Additive, never a replacement
//!
//! `samples/benchmark` stays frozen at 10 fixtures,
//! `samples/benchmark/session/session-tasks.json` at 12 turns, and
//! `CTXPACK-1802-session-report.json` remains *the* STREAM-304 artifact. This is
//! a second artifact beside it, reusing the STREAM-304 `approx_cl100k`
//! tokenizer and the real [`dispatch_tool`] path — no tokenizer rework, no
//! second token model, no new hard threshold for real code.
//!
//! # Corpus by rule, not by list
//!
//! A hand-picked file list is a corpus that can be cherry-picked later, so the
//! corpus is a *rule*: every **git-tracked** file under [`CORPUS_ROOTS`] whose
//! language `Language::from_path` recognises and whose size is at least
//! [`MIN_SOURCE_BYTES`]. Excluded files are enumerated **in the artifact** with
//! a reason each, so an exclusion is reviewable rather than invisible.
//!
//! # Ratchet, not target
//!
//! The recorded distribution *is* the baseline:
//! [`compare_to_baseline`] fails when a fresh run is worse than the committed
//! one by more than [`RATCHET_TOLERANCE`]. There is deliberately no new hard
//! threshold for real code — `TOKEN_REDUCTION_TARGET` keeps meaning what
//! STREAM-304 made it mean, and a real file below it is *reported and named*
//! rather than silently accepted or used to weaken the target.

use crate::platform::{dispatch_tool, DEFAULT_RESPONSE_BUDGET_TOKENS};
use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use symbotree_core::Language;
use symbotree_stream::{percentile_cutoff, ApproxCl100kTokenizer, TOKEN_REDUCTION_TARGET};

/// Repository-relative roots holding first-party source. `third_party/` and
/// `samples/` are deliberately absent: vendored code is out of scope for this
/// epic, and `samples/` is where the frozen synthetic corpus lives.
pub const CORPUS_ROOTS: [&str; 2] = ["crates", "python/symbotree_orchestrator"];

/// Minimum source size for corpus membership, in bytes.
///
/// Below roughly half a kilobyte a packed reply is dominated by its own
/// envelope (paths, metric field names) rather than by the file, so such a file
/// measures the transport and not the compression. 512 bytes excludes exactly
/// the two module shims in this tree (`__main__.py` at 81 bytes and
/// `__init__.py` at 97) and nothing else, and every exclusion is listed in the
/// artifact with its size.
pub const MIN_SOURCE_BYTES: u64 = 512;

/// How far a fresh run may fall below the committed baseline before the ratchet
/// test fails.
///
/// One percentage point of reduction ratio. Sized to be well inside the noise
/// floor of the measurement (which is deterministic — same tokenizer, same
/// cutoff, same files — so the only real source of movement is a genuine
/// ranking or serialization change) while still absorbing the ordinary churn of
/// editing the corpus itself: this baseline measures the repository's own
/// sources, so every commit to `crates/` changes the input.
pub const RATCHET_TOLERANCE: f64 = 0.01;

/// Committed artifact path, relative to the repository root.
pub const REPORT_REL_PATH: &str =
    "docs/project-files/08-ctxpack/CTXPACK-2002-real-repo-report.json";

/// Opt-in fast path for the ratchet test: set to a per-language file cap to
/// measure a bounded sample instead of the whole corpus.
///
/// The full run is **the** baseline and is what a plain `cargo test --workspace`
/// and CI execute: 262 files, ~45 s in a release build and ~135 s in the debug
/// test profile, entirely offline. A sample cannot be compared against a
/// full-corpus baseline without producing false verdicts (a sampled `min` can
/// only improve), so setting this variable runs the measurement and *reports*
/// that the comparison was skipped rather than comparing the wrong things.
pub const FAST_PATH_ENV: &str = "SYMBOTREE_REAL_REPO_MAX_FILES_PER_LANGUAGE";

/// Per-language cap requested through [`FAST_PATH_ENV`], if any.
pub fn fast_path_cap() -> Option<usize> {
    std::env::var(FAST_PATH_ENV)
        .ok()
        .and_then(|value| value.trim().parse::<usize>().ok())
        .filter(|cap| *cap > 0)
}

/// Human-readable statement of the corpus rule, recorded in the artifact so the
/// membership criterion travels with the numbers.
pub const CORPUS_RULE: &str = "every git-tracked file under crates/ or \
python/symbotree_orchestrator/ whose language Language::from_path recognises and \
whose size is >= MIN_SOURCE_BYTES; exclusions are enumerated with reasons in \
this artifact";

/// One measured file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileMeasurement {
    pub path: String,
    pub language: String,
    pub source_bytes: usize,
    pub source_tokens: usize,
    pub stream_tokens: usize,
    pub reduction_ratio: f64,
    pub context_loss: bool,
    pub retained_symbols: usize,
    pub pre_threshold_symbols: usize,
    /// CTXPACK-1904: present only when the requested cutoff reported
    /// `context_loss` and a lower one was used instead.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effective_threshold_percentile: Option<f64>,
    /// CTXPACK-1801/1903/1905: `true` when the dispatch-point budget clamp
    /// truncated the reply for this file.
    pub clamped: bool,
}

impl FileMeasurement {
    fn escalated(&self) -> bool {
        self.effective_threshold_percentile.is_some()
    }
}

/// A file the corpus rule admitted by location but rejected by content, with the
/// reason recorded so the exclusion is reviewable.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Exclusion {
    pub path: String,
    pub reason: String,
    pub source_bytes: u64,
}

/// A real file that lands below the STREAM-304 per-file target, named and
/// characterised rather than averaged away.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubTargetFile {
    pub path: String,
    pub language: String,
    pub reduction_ratio: f64,
    pub source_tokens: usize,
    pub pre_threshold_symbols: usize,
    /// Cause class: `data-literal-heavy`, `generated`, `very-small`, or
    /// `unclassified` when none of those explain it.
    pub cause_class: String,
}

/// The distribution over one language, or over the whole corpus.
///
/// An aggregate alone hides the only question that matters for a regression
/// guard — *which* file got worse — so the quantiles, the named worst files and
/// every count that can be non-zero are all recorded.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Distribution {
    pub file_count: usize,
    pub source_tokens: usize,
    pub stream_tokens: usize,
    /// `1 - stream_tokens / source_tokens` over the whole group.
    pub aggregate_reduction_ratio: f64,
    pub min_reduction_ratio: f64,
    pub p25_reduction_ratio: f64,
    pub median_reduction_ratio: f64,
    pub p75_reduction_ratio: f64,
    pub max_reduction_ratio: f64,
    /// Worst files by reduction ratio, named.
    pub worst_files: Vec<(String, f64)>,
    /// Files below [`TOKEN_REDUCTION_TARGET`]. Reported, never used to move it.
    pub below_target_count: usize,
    pub context_loss_count: usize,
    /// CTXPACK-1904 escalations — the first measurement of that fix on
    /// non-synthetic code.
    pub escalated_count: usize,
    /// Effective cutoff → how many files escalated to it.
    pub escalation_cutoffs: BTreeMap<String, usize>,
    /// CTXPACK-1903/1905 clamps — likewise the first measurement on real code.
    pub clamped_count: usize,
}

/// How many worst files each distribution names.
const WORST_FILES_REPORTED: usize = 5;

fn distribution(files: &[&FileMeasurement]) -> Distribution {
    let source_tokens: usize = files.iter().map(|f| f.source_tokens).sum();
    let stream_tokens: usize = files.iter().map(|f| f.stream_tokens).sum();
    let mut ratios: Vec<f64> = files.iter().map(|f| f.reduction_ratio).collect();
    ratios.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let quantile = |q: f64| {
        if ratios.is_empty() {
            0.0
        } else {
            percentile_cutoff(&ratios, q)
        }
    };
    let mut worst: Vec<&&FileMeasurement> = files.iter().collect();
    worst.sort_by(|a, b| {
        a.reduction_ratio
            .partial_cmp(&b.reduction_ratio)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut escalation_cutoffs: BTreeMap<String, usize> = BTreeMap::new();
    for file in files {
        if let Some(cutoff) = file.effective_threshold_percentile {
            *escalation_cutoffs
                .entry(format!("{cutoff:.0}"))
                .or_insert(0) += 1;
        }
    }
    Distribution {
        file_count: files.len(),
        source_tokens,
        stream_tokens,
        aggregate_reduction_ratio: if source_tokens == 0 {
            0.0
        } else {
            1.0 - (stream_tokens as f64 / source_tokens as f64)
        },
        min_reduction_ratio: ratios.first().copied().unwrap_or(0.0),
        p25_reduction_ratio: quantile(25.0),
        median_reduction_ratio: quantile(50.0),
        p75_reduction_ratio: quantile(75.0),
        max_reduction_ratio: ratios.last().copied().unwrap_or(0.0),
        worst_files: worst
            .iter()
            .take(WORST_FILES_REPORTED)
            .map(|f| (f.path.clone(), f.reduction_ratio))
            .collect(),
        below_target_count: files
            .iter()
            .filter(|f| f.reduction_ratio + f64::EPSILON < TOKEN_REDUCTION_TARGET)
            .count(),
        context_loss_count: files.iter().filter(|f| f.context_loss).count(),
        escalated_count: files.iter().filter(|f| f.escalated()).count(),
        escalation_cutoffs,
        clamped_count: files.iter().filter(|f| f.clamped).count(),
    }
}

/// The committed baseline artifact.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RealRepoBaselineReport {
    pub ticket: String,
    /// The membership criterion, in words, beside the numbers it produced.
    pub corpus_rule: String,
    pub corpus_roots: Vec<String>,
    pub min_source_bytes: u64,
    pub tokenizer: String,
    pub threshold_percentile: f64,
    pub response_budget_tokens: usize,
    /// STREAM-304's per-file target, reported for reference. This baseline is a
    /// *ratchet*, so it never introduces a target of its own.
    pub file_reduction_target: f64,
    pub ratchet_tolerance: f64,
    pub overall: Distribution,
    pub by_language: BTreeMap<String, Distribution>,
    /// Every file the corpus rule rejected, with a reason.
    pub excluded: Vec<Exclusion>,
    /// Real files below `TOKEN_REDUCTION_TARGET`, named and characterised.
    pub sub_target_files: Vec<SubTargetFile>,
    pub files: Vec<FileMeasurement>,
    /// What the two corpora do and do not evidence, recorded in the artifact so
    /// the scope travels with the numbers.
    pub evidence_scope: Vec<String>,
    pub requires_live_daemon: bool,
    pub requires_gpu: bool,
    pub requires_network: bool,
    pub public_edge_allow_tools: String,
    pub widens_public_cloud_run: bool,
    /// `true` when the run measured a non-empty, multi-language corpus with no
    /// clamped reply. Deliberately **not** a reduction threshold.
    pub ok: bool,
}

/// Harness inputs.
#[derive(Debug, Clone)]
pub struct RealRepoBaselineOptions {
    pub root: PathBuf,
    pub cache: Option<String>,
    pub threshold: f64,
    pub budget_tokens: Option<usize>,
    /// Fast path: measure at most this many files per language, in corpus order.
    /// The full run is the baseline; this exists so a developer loop does not
    /// have to pay for it.
    pub max_files_per_language: Option<usize>,
}

impl Default for RealRepoBaselineOptions {
    fn default() -> Self {
        Self {
            root: PathBuf::from("."),
            cache: None,
            threshold: crate::platform::DEFAULT_PACK_THRESHOLD_PERCENTILE,
            budget_tokens: None,
            max_files_per_language: None,
        }
    }
}

/// Git-tracked paths under [`CORPUS_ROOTS`], in git's own order.
fn git_tracked_paths(root: &Path) -> Result<Vec<String>> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .arg("ls-files")
        .args(CORPUS_ROOTS)
        .output()
        .context("running `git ls-files` to enumerate the corpus")?;
    if !output.status.success() {
        return Err(anyhow!(
            "`git ls-files` failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect())
}

/// Characterise why a real file compresses badly, so a sub-target file is a
/// decision rather than an anomaly.
fn cause_class(file: &FileMeasurement) -> String {
    if file.source_bytes < 2_048 {
        "very-small".into()
    } else if file.pre_threshold_symbols * 40 < file.source_tokens {
        // Few structural symbols relative to source mass: the file is mostly
        // data, so there is little structure to compress away.
        "data-literal-heavy".into()
    } else {
        "unclassified".into()
    }
}

/// Measure the corpus through the real `pack_context` dispatch point.
pub fn run_real_repo_baseline(options: &RealRepoBaselineOptions) -> Result<RealRepoBaselineReport> {
    let root = options.root.as_path();
    let tokenizer = ApproxCl100kTokenizer;
    let tracked = git_tracked_paths(root)?;

    let mut excluded: Vec<Exclusion> = Vec::new();
    let mut candidates: Vec<(String, String)> = Vec::new();
    for rel in &tracked {
        let abs = root.join(rel);
        let size = std::fs::metadata(&abs).map(|m| m.len()).unwrap_or(0);
        let language = Language::from_path(&abs.to_string_lossy());
        if matches!(language, Language::Unknown) {
            excluded.push(Exclusion {
                path: rel.clone(),
                reason: "Language::from_path does not recognise this extension, so \
                         pack_context cannot pack it"
                    .into(),
                source_bytes: size,
            });
            continue;
        }
        if size < MIN_SOURCE_BYTES {
            excluded.push(Exclusion {
                path: rel.clone(),
                reason: format!(
                    "below the documented MIN_SOURCE_BYTES minimum ({MIN_SOURCE_BYTES}): \
                     a reply this small measures its own envelope, not the compression"
                ),
                source_bytes: size,
            });
            continue;
        }
        candidates.push((rel.clone(), language.as_str().to_string()));
    }

    if let Some(cap) = options.max_files_per_language {
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        candidates.retain(|(_, language)| {
            let count = seen.entry(language.clone()).or_insert(0);
            *count += 1;
            *count <= cap
        });
    }

    let mut files: Vec<FileMeasurement> = Vec::with_capacity(candidates.len());
    for (rel, _language) in &candidates {
        let abs = root.join(rel).to_string_lossy().into_owned();
        let mut args = json!({
            "paths": [abs],
            "mode": "comprehend",
            "threshold": options.threshold,
            // One session scope for the whole run: the static schema prefix is
            // billed once by construction, exactly as a client would receive it,
            // and it never enters the per-file reduction numbers.
            "session_id": "ctxpack-2002-real-repo-baseline",
        });
        if let Some(cache) = options.cache.as_deref() {
            args["cache"] = json!(cache);
        }
        if let Some(budget) = options.budget_tokens {
            args["budget_tokens"] = json!(budget);
        }
        let reply =
            dispatch_tool("pack_context", args).with_context(|| format!("packing {rel}"))?;
        let clamped = reply
            .get("clamped")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let Some(file) = reply
            .get("files")
            .and_then(Value::as_array)
            .and_then(|files| files.first())
        else {
            // A clamped reply drops the per-file rows; record the clamp rather
            // than dropping the file from the corpus.
            files.push(FileMeasurement {
                path: rel.clone(),
                language: Language::from_path(rel).as_str().to_string(),
                source_bytes: std::fs::metadata(root.join(rel))
                    .map(|m| m.len() as usize)
                    .unwrap_or(0),
                source_tokens: 0,
                stream_tokens: 0,
                reduction_ratio: 0.0,
                context_loss: false,
                retained_symbols: 0,
                pre_threshold_symbols: 0,
                effective_threshold_percentile: None,
                clamped: true,
            });
            continue;
        };
        let source_bytes = std::fs::read(root.join(rel))
            .map(|bytes| bytes.len())
            .unwrap_or(0);
        let _ = &tokenizer;
        files.push(FileMeasurement {
            path: rel.clone(),
            language: file
                .get("language")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string(),
            source_bytes,
            source_tokens: file.get("raw_tokens").and_then(Value::as_u64).unwrap_or(0) as usize,
            stream_tokens: file
                .get("stream_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            reduction_ratio: file
                .get("reduction_ratio")
                .and_then(Value::as_f64)
                .unwrap_or(0.0),
            context_loss: file
                .get("context_loss")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            retained_symbols: file
                .get("retained_symbols")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            pre_threshold_symbols: file
                .get("pre_threshold_symbols")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
            effective_threshold_percentile: file
                .get("effective_threshold_percentile")
                .and_then(Value::as_f64),
            clamped,
        });
    }

    if files.is_empty() {
        return Err(anyhow!(
            "the corpus rule matched no files under {CORPUS_ROOTS:?}; \
             is this a git checkout?"
        ));
    }

    let all: Vec<&FileMeasurement> = files.iter().collect();
    let overall = distribution(&all);
    let mut by_language: BTreeMap<String, Distribution> = BTreeMap::new();
    let mut languages: Vec<String> = files.iter().map(|f| f.language.clone()).collect();
    languages.sort();
    languages.dedup();
    for language in &languages {
        let group: Vec<&FileMeasurement> =
            files.iter().filter(|f| &f.language == language).collect();
        by_language.insert(language.clone(), distribution(&group));
    }

    let sub_target_files: Vec<SubTargetFile> = files
        .iter()
        .filter(|f| f.reduction_ratio + f64::EPSILON < TOKEN_REDUCTION_TARGET)
        .map(|f| SubTargetFile {
            path: f.path.clone(),
            language: f.language.clone(),
            reduction_ratio: f.reduction_ratio,
            source_tokens: f.source_tokens,
            pre_threshold_symbols: f.pre_threshold_symbols,
            cause_class: cause_class(f),
        })
        .collect();

    let ok = languages.len() > 1 && overall.clamped_count == 0 && overall.file_count > 0;

    Ok(RealRepoBaselineReport {
        ticket: "CTXPACK-2002".into(),
        corpus_rule: CORPUS_RULE.into(),
        corpus_roots: CORPUS_ROOTS.iter().map(|r| r.to_string()).collect(),
        min_source_bytes: MIN_SOURCE_BYTES,
        tokenizer: ApproxCl100kTokenizer::MODEL_ID.into(),
        threshold_percentile: options.threshold,
        response_budget_tokens: options
            .budget_tokens
            .unwrap_or(DEFAULT_RESPONSE_BUDGET_TOKENS),
        file_reduction_target: TOKEN_REDUCTION_TARGET,
        ratchet_tolerance: RATCHET_TOLERANCE,
        overall,
        by_language,
        excluded,
        sub_target_files,
        files,
        evidence_scope: vec![
            "samples/benchmark (10 synthetic STREAM-304 fixtures) is a LOWER bound for \
             this repository's own code: the fixtures are already dense with control \
             flow, so the percentile cutoff has little boilerplate to drop."
                .into(),
            "This artifact measures real first-party code under crates/ and \
             python/symbotree_orchestrator/, which reduces more than the synthetic \
             suite does."
                .into(),
            "Neither corpus is evidence about a third-party repository; no third-party \
             code is vendored for this measurement."
                .into(),
        ],
        requires_live_daemon: false,
        requires_gpu: false,
        requires_network: false,
        public_edge_allow_tools: "autonomy-edge".into(),
        widens_public_cloud_run: false,
        ok,
    })
}

/// One way a fresh run came back worse than the committed baseline.
#[derive(Debug, Clone, Serialize)]
pub struct RatchetRegression {
    pub metric: String,
    pub baseline: f64,
    pub fresh: f64,
    pub tolerance: f64,
}

/// Ratchet: a fresh run may not fall below the committed baseline by more than
/// [`RATCHET_TOLERANCE`], and may not newly clamp, lose context, or drop
/// languages.
///
/// Deliberately *not* a threshold on the reduction ratio: real code is allowed
/// to compress however it compresses, and only a **regression against what was
/// already measured** is a failure.
pub fn compare_to_baseline(
    baseline: &RealRepoBaselineReport,
    fresh: &RealRepoBaselineReport,
) -> Vec<RatchetRegression> {
    let mut regressions = Vec::new();
    fn check(out: &mut Vec<RatchetRegression>, metric: &str, base: f64, now: f64) {
        if now + RATCHET_TOLERANCE < base {
            out.push(RatchetRegression {
                metric: metric.to_string(),
                baseline: base,
                fresh: now,
                tolerance: RATCHET_TOLERANCE,
            });
        }
    }
    check(
        &mut regressions,
        "overall.aggregate_reduction_ratio",
        baseline.overall.aggregate_reduction_ratio,
        fresh.overall.aggregate_reduction_ratio,
    );
    check(
        &mut regressions,
        "overall.min_reduction_ratio",
        baseline.overall.min_reduction_ratio,
        fresh.overall.min_reduction_ratio,
    );
    check(
        &mut regressions,
        "overall.median_reduction_ratio",
        baseline.overall.median_reduction_ratio,
        fresh.overall.median_reduction_ratio,
    );
    for (language, base) in &baseline.by_language {
        match fresh.by_language.get(language) {
            Some(now) => {
                check(
                    &mut regressions,
                    &format!("{language}.aggregate_reduction_ratio"),
                    base.aggregate_reduction_ratio,
                    now.aggregate_reduction_ratio,
                );
                check(
                    &mut regressions,
                    &format!("{language}.min_reduction_ratio"),
                    base.min_reduction_ratio,
                    now.min_reduction_ratio,
                );
            }
            None => regressions.push(RatchetRegression {
                metric: format!("{language}.file_count"),
                baseline: base.file_count as f64,
                fresh: 0.0,
                tolerance: 0.0,
            }),
        }
    }
    // Counts ratchet exactly: a new clamp, a new context loss, or a new
    // sub-target file is a regression at any magnitude.
    for (metric, base, now) in [
        (
            "overall.clamped_count",
            baseline.overall.clamped_count,
            fresh.overall.clamped_count,
        ),
        (
            "overall.context_loss_count",
            baseline.overall.context_loss_count,
            fresh.overall.context_loss_count,
        ),
        (
            "overall.below_target_count",
            baseline.overall.below_target_count,
            fresh.overall.below_target_count,
        ),
    ] {
        if now > base {
            regressions.push(RatchetRegression {
                metric: metric.to_string(),
                baseline: base as f64,
                fresh: now as f64,
                tolerance: 0.0,
            });
        }
    }
    regressions
}

/// Load the committed baseline artifact.
pub fn load_baseline(root: &Path) -> Result<RealRepoBaselineReport> {
    let path = root.join(REPORT_REL_PATH);
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("reading the committed baseline {REPORT_REL_PATH}"))?;
    Ok(serde_json::from_str(&text)?)
}

/// WORLD-3305 real-repo KPI ratchet: RepoFitRatio = stream/B; Travel mandatory
/// when > 1; clamp/loss must stay at the CTXPACK-2002 zeros.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct WorldRepoFitRatchet {
    pub ticket: String,
    pub source: String,
    pub stream_tokens: usize,
    pub budget_tokens: usize,
    pub repo_fit_ratio: f64,
    pub travel_mandatory: bool,
    pub clamped_count: usize,
    pub context_loss_count: usize,
}

pub fn repo_fit_ratio(stream_tokens: usize, budget_tokens: usize) -> f64 {
    if budget_tokens == 0 {
        f64::INFINITY
    } else {
        stream_tokens as f64 / budget_tokens as f64
    }
}

pub fn travel_mandatory_for_repo_fit(ratio: f64) -> bool {
    ratio > 1.0
}

pub fn world_repo_fit_ratchet(
    stream_tokens: usize,
    budget_tokens: usize,
    clamped_count: usize,
    context_loss_count: usize,
) -> WorldRepoFitRatchet {
    let ratio = repo_fit_ratio(stream_tokens, budget_tokens);
    WorldRepoFitRatchet {
        ticket: "WORLD-3305".into(),
        source: "CTXPACK-2002".into(),
        stream_tokens,
        budget_tokens,
        repo_fit_ratio: ratio,
        travel_mandatory: travel_mandatory_for_repo_fit(ratio),
        clamped_count,
        context_loss_count,
    }
}

/// Load the committed CTXPACK-2002 artifact and emit the WORLD-3305 ratchet.
pub fn world_repo_fit_ratchet_from_committed() -> WorldRepoFitRatchet {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let baseline = load_baseline(&root).expect("committed CTXPACK-2002 baseline");
    world_repo_fit_ratchet(
        baseline.overall.stream_tokens,
        baseline.response_budget_tokens,
        baseline.overall.clamped_count,
        baseline.overall.context_loss_count,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("workspace root")
            .to_path_buf()
    }

    fn options(dir: &tempfile::TempDir) -> RealRepoBaselineOptions {
        RealRepoBaselineOptions {
            root: repo_root(),
            cache: Some(
                dir.path()
                    .join("real-repo.db")
                    .to_string_lossy()
                    .into_owned(),
            ),
            ..RealRepoBaselineOptions::default()
        }
    }

    /// The committed artifact is the baseline, and the ratchet holds: a fresh
    /// run may not fall below it by more than the documented tolerance.
    ///
    /// This is the guard CTXPACK-2003 is measured against, so it runs the whole
    /// corpus rather than a sample — ~135 s in the debug test profile. Set
    /// [`FAST_PATH_ENV`] to opt a developer loop out; CI and a plain
    /// `cargo test --workspace` run the real thing.
    #[test]
    fn fresh_run_does_not_regress_against_the_committed_baseline() {
        let dir = tempfile::tempdir().expect("tempdir");
        let baseline = load_baseline(&repo_root()).expect("committed baseline");
        if let Some(cap) = fast_path_cap() {
            let sampled = run_real_repo_baseline(&RealRepoBaselineOptions {
                max_files_per_language: Some(cap),
                ..options(&dir)
            })
            .expect("baseline runs");
            // A sample cannot be compared against a full-corpus baseline
            // without producing false verdicts, so say so instead of pretending.
            eprintln!(
                "{FAST_PATH_ENV}={cap}: measured {} of {} files; ratchet comparison SKIPPED",
                sampled.overall.file_count, baseline.overall.file_count
            );
            assert!(sampled.ok);
            return;
        }
        let fresh = run_real_repo_baseline(&options(&dir)).expect("baseline runs");
        let regressions = compare_to_baseline(&baseline, &fresh);
        assert!(
            regressions.is_empty(),
            "real-repository compression regressed against \
             {REPORT_REL_PATH}: {regressions:#?}\n\
             If this is intended, re-run \
             `cargo run -p symbotree-daemon --bin symbotree-real-repo-baseline -- --write` \
             and say why in the PR."
        );
        assert!(fresh.ok, "baseline verdict not ok: {fresh:?}");
    }

    /// The corpus is a rule, so it must be reproducible, multi-language, and
    /// account for every file it rejected.
    ///
    /// The rule is verified over the **committed** full corpus (which the ratchet
    /// test above reproduces) plus a fast fresh run, so this test does not pay for
    /// a second full measurement.
    #[test]
    fn corpus_is_defined_by_rule_and_every_exclusion_is_justified() {
        let baseline = load_baseline(&repo_root()).expect("committed baseline");
        assert!(baseline.by_language.len() > 1, "corpus must span languages");
        assert!(baseline.overall.file_count >= 100);
        assert_eq!(baseline.files.len(), baseline.overall.file_count);
        assert_eq!(baseline.min_source_bytes, MIN_SOURCE_BYTES);
        assert!(baseline.corpus_rule.contains("git-tracked"));
        assert!(
            !baseline.excluded.is_empty(),
            "exclusions must be enumerated"
        );
        for exclusion in &baseline.excluded {
            assert!(
                !exclusion.reason.trim().is_empty(),
                "exclusion {} has no recorded reason",
                exclusion.path
            );
        }
        // Membership is by rule: every measured file sits inside the declared
        // roots and clears the documented minimum size.
        for file in &baseline.files {
            assert!(
                CORPUS_ROOTS.iter().any(|r| file.path.starts_with(r)),
                "{} is outside the declared corpus roots",
                file.path
            );
            assert!(file.source_bytes as u64 >= MIN_SOURCE_BYTES);
        }
        // And a fresh enumeration still applies the same rule.
        let dir = tempfile::tempdir().expect("tempdir");
        let fresh = run_real_repo_baseline(&RealRepoBaselineOptions {
            max_files_per_language: Some(8),
            ..options(&dir)
        })
        .expect("baseline runs");
        assert_eq!(fresh.corpus_rule, baseline.corpus_rule);
        assert_eq!(fresh.excluded.len(), baseline.excluded.len());
        assert!(fresh.by_language.len() > 1);
    }

    /// The escalation and clamp counts are the point, not a footnote: they are
    /// the first measurement of CTXPACK-1903/1904/1905 on non-synthetic code.
    #[test]
    fn distribution_reports_escalations_clamps_and_the_named_worst_files() {
        let dir = tempfile::tempdir().expect("tempdir");
        let report = run_real_repo_baseline(&RealRepoBaselineOptions {
            // Fast path: the distribution *shape* is asserted here, and the
            // full-corpus numbers are asserted by the ratchet test above.
            max_files_per_language: Some(12),
            ..options(&dir)
        })
        .expect("baseline runs");

        assert!(!report.overall.worst_files.is_empty());
        for (path, ratio) in &report.overall.worst_files {
            assert!(report.files.iter().any(|f| &f.path == path));
            assert!((0.0..=1.0).contains(ratio));
        }
        // Quantiles are ordered, so the distribution is a distribution.
        let d = &report.overall;
        assert!(d.min_reduction_ratio <= d.p25_reduction_ratio);
        assert!(d.p25_reduction_ratio <= d.median_reduction_ratio);
        assert!(d.median_reduction_ratio <= d.p75_reduction_ratio);
        assert!(d.p75_reduction_ratio <= d.max_reduction_ratio);
        // Every escalated file names the cutoff it escalated to, and every
        // cutoff is one CTXPACK-1904 documented.
        assert_eq!(
            d.escalated_count,
            d.escalation_cutoffs.values().sum::<usize>()
        );
        for cutoff in d.escalation_cutoffs.keys() {
            let value: f64 = cutoff.parse().expect("numeric cutoff");
            assert!(
                crate::platform::PACK_THRESHOLD_FALLBACKS.contains(&value),
                "escalation cutoff {cutoff} is not one of the documented fallbacks"
            );
        }
        // Real code is not expected to clamp at the default budget: pack_context
        // replies scale with the *stream*, which is what CTXPACK-1801 bounded.
        assert_eq!(d.clamped_count, 0);
    }

    /// A ratchet is only a ratchet if it fails on a regression.
    #[test]
    fn ratchet_fails_on_a_regression_and_passes_on_an_improvement() {
        let dir = tempfile::tempdir().expect("tempdir");
        let baseline = run_real_repo_baseline(&RealRepoBaselineOptions {
            max_files_per_language: Some(6),
            ..options(&dir)
        })
        .expect("baseline runs");

        let mut worse = baseline.clone();
        worse.overall.aggregate_reduction_ratio -= 0.05;
        let regressions = compare_to_baseline(&baseline, &worse);
        assert!(
            regressions
                .iter()
                .any(|r| r.metric == "overall.aggregate_reduction_ratio"),
            "a 5-point drop must trip the ratchet: {regressions:?}"
        );

        let mut clamped = baseline.clone();
        clamped.overall.clamped_count += 1;
        assert!(
            compare_to_baseline(&baseline, &clamped)
                .iter()
                .any(|r| r.metric == "overall.clamped_count"),
            "a new clamped reply must trip the ratchet at any magnitude"
        );

        let mut better = baseline.clone();
        better.overall.aggregate_reduction_ratio += 0.05;
        better.overall.min_reduction_ratio += 0.05;
        assert!(compare_to_baseline(&baseline, &better).is_empty());

        // Within tolerance is not a regression.
        let mut jittered = baseline.clone();
        jittered.overall.aggregate_reduction_ratio -= RATCHET_TOLERANCE / 2.0;
        assert!(compare_to_baseline(&baseline, &jittered).is_empty());
    }

    /// The synthetic suite is untouched: this is an addition beside it.
    #[test]
    fn the_frozen_synthetic_suite_is_not_replaced() {
        let manifest = std::fs::read_to_string(repo_root().join("samples/benchmark/MANIFEST.txt"))
            .expect("STREAM-304 manifest");
        assert_eq!(
            manifest.lines().filter(|l| !l.trim().is_empty()).count(),
            10,
            "samples/benchmark must stay frozen at 10 STREAM-304 fixtures"
        );
        let session = crate::session_accounting::session_tasks().expect("task list");
        assert_eq!(session.1.len(), 12, "session-tasks.json must stay 12 turns");
        // And no corpus file comes from the frozen suite.
        let dir = tempfile::tempdir().expect("tempdir");
        let report = run_real_repo_baseline(&RealRepoBaselineOptions {
            max_files_per_language: Some(4),
            ..options(&dir)
        })
        .expect("baseline runs");
        assert!(report.files.iter().all(|f| !f.path.starts_with("samples/")));
    }

    #[test]
    fn world_3305_repo_fit_ratchet_from_2002_numbers() {
        let r = world_repo_fit_ratchet_from_committed();
        assert!(r.repo_fit_ratio > 1.0);
        assert!(r.travel_mandatory);
        assert_eq!(r.clamped_count, 0);
        assert_eq!(r.context_loss_count, 0);
        let direct = world_repo_fit_ratchet(33_017, 8_000, 0, 0);
        assert!(direct.travel_mandatory);
        assert!((direct.repo_fit_ratio - repo_fit_ratio(33_017, 8_000)).abs() < 1e-12);
    }
}
