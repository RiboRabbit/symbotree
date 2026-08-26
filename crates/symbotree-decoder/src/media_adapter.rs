//! AGENT-3707 — Non-AST adapter lattice (JSON / YAML / Markdown).
//!
//! Dual-rail beside AST Mut (`execute_ast_surgery` K_core / `ast_splice_v1`):
//! adapter patches + schema/heading verify only — **never** freeform whole-file
//! dumps as Mut authority. Lockfile-class paths refuse mutate with rate \(=1.0\).
//!
//! Media cost \(c_m\) folds into the same Evict_B / knapsack invariant:
//! \(\sum_v c(v) + c_m \le B\).

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::path::Path;
use thiserror::Error;

/// Ticket id for honesty envelopes / evidence.
pub const MEDIA_ADAPTER_TICKET: &str = "AGENT-3707";
/// Schema pin for [`MediaPatch`].
pub const MEDIA_ADAPTER_SCHEMA: &str = "media_adapter_v1";
/// `replacement_kind` / rail tag (not in \(K_{\mathrm{core}}\)).
pub const MEDIA_ADAPTER_KIND: &str = "media_adapter_v1";

/// Lockfile basenames — mutate refuse rate must be exactly 1.0.
pub const LOCKFILE_BASENAMES: &[&str] = &[
    "Cargo.lock",
    "package-lock.json",
    "poetry.lock",
    "yarn.lock",
    "pnpm-lock.yaml",
    "pnpm-lock.yml",
    "go.sum",
    "Gemfile.lock",
    "composer.lock",
];

/// Media kinds admitted by the lattice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    Json,
    Yaml,
    Markdown,
}

impl MediaKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Yaml => "yaml",
            Self::Markdown => "markdown",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "json" => Some(Self::Json),
            "yaml" | "yml" => Some(Self::Yaml),
            "markdown" | "md" => Some(Self::Markdown),
            _ => None,
        }
    }
}

/// RFC6902-class JSON Patch op (documented subset).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct JsonPatchOp {
    pub op: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
}

/// Non-AST Mut authority — adapter patch only (no whole-file dump field).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MediaPatch {
    /// Must equal [`MEDIA_ADAPTER_SCHEMA`].
    pub schema: String,
    /// `json` | `yaml` | `markdown`.
    pub media: String,
    /// RFC6902 ops for JSON/YAML documents.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ops: Vec<JsonPatchOp>,
    /// Markdown: heading hub text (ATX `#`..`######`, text match).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading: Option<String>,
    /// Markdown: replacement section body (excluding the heading line).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section_body: Option<String>,
    /// Minimal schema verify: required object keys that must exist post-apply.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub schema_required: Vec<String>,
    /// Forbidden freeform dump channel — presence ⇒ structured refuse.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whole_file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dump: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub freeform: Option<String>,
}

impl MediaPatch {
    pub fn json_replace(pointer: &str, value: Value) -> Self {
        Self {
            schema: MEDIA_ADAPTER_SCHEMA.into(),
            media: "json".into(),
            ops: vec![JsonPatchOp {
                op: "replace".into(),
                path: pointer.into(),
                from: None,
                value: Some(value),
            }],
            heading: None,
            section_body: None,
            schema_required: Vec::new(),
            whole_file: None,
            dump: None,
            freeform: None,
        }
    }
}

#[derive(Debug, Error)]
pub enum MediaAdapterError {
    #[error("lockfile_mutate_refuse: {0}")]
    LockfileRefuse(String),
    #[error("path_escape: {0}")]
    PathEscape(String),
    #[error("malformed_media_patch: {0}")]
    Malformed(String),
    #[error("freeform_dump_refuse: {0}")]
    FreeformDump(String),
    #[error("invalid_json_patch: {0}")]
    InvalidPatch(String),
    #[error("schema_miss: {0}")]
    SchemaMiss(String),
    #[error("heading_hub_miss: {0}")]
    HeadingMiss(String),
    #[error("media_budget_exceeded: sum_c+c_m={sum} > B={budget}")]
    BudgetExceeded { sum: usize, budget: usize },
    #[error("media_on_ast_path: {0}")]
    MediaOnAstPath(String),
    #[error("ast_on_media_path: prefer media_adapter_v1 for {0}")]
    AstOnMediaPath(String),
    #[error("unsupported_media: {0}")]
    UnsupportedMedia(String),
    #[error("parse_error: {0}")]
    Parse(String),
    #[error("io: {0}")]
    Io(String),
}

impl MediaAdapterError {
    pub fn refuse_code(&self) -> &'static str {
        match self {
            Self::LockfileRefuse(_) => "lockfile_mutate_refuse",
            Self::PathEscape(_) => "path_escape",
            Self::Malformed(_) => "malformed_media_patch",
            Self::FreeformDump(_) => "freeform_dump_refuse",
            Self::InvalidPatch(_) => "invalid_json_patch",
            Self::SchemaMiss(_) => "schema_miss",
            Self::HeadingMiss(_) => "heading_hub_miss",
            Self::BudgetExceeded { .. } => "media_budget_exceeded",
            Self::MediaOnAstPath(_) => "media_on_ast_path",
            Self::AstOnMediaPath(_) => "ast_rail_preferred",
            Self::UnsupportedMedia(_) => "unsupported_media",
            Self::Parse(_) => "media_parse_error",
            Self::Io(_) => "media_io_error",
        }
    }
}

/// Honesty report for adapter apply (mirrors surgery applied/persisted fields).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaAdapterReport {
    pub ok: bool,
    pub ticket: &'static str,
    pub rail: &'static str,
    pub path: String,
    pub media: String,
    pub dry_run: bool,
    pub applied: u64,
    pub persisted: bool,
    pub verified: bool,
    pub c_m: usize,
    pub working_set_cost: usize,
    pub budget_tokens: usize,
    pub budget_ok: bool,
    pub modified_source: Option<String>,
    pub refuse_code: Option<String>,
    pub error: Option<String>,
    pub mcp_tools_new: u64,
}

impl MediaAdapterReport {
    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or_else(|_| json!({ "ok": false }))
    }
}

/// \(O(1)\) basename classification for lockfile mutate refuse.
pub fn is_lockfile_path(path: &str) -> bool {
    let name = Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    LOCKFILE_BASENAMES
        .iter()
        .any(|b| name.eq_ignore_ascii_case(b))
}

/// Classify media from path extension (lockfiles excluded even if `.json`).
pub fn classify_media_path(path: &str) -> Option<MediaKind> {
    if is_lockfile_path(path) {
        return None;
    }
    let ext = Path::new(path)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "json" => Some(MediaKind::Json),
        "yaml" | "yml" => Some(MediaKind::Yaml),
        "md" | "markdown" => Some(MediaKind::Markdown),
        _ => None,
    }
}

/// Source-language extensions where AST rail (3704/3706) is strictly preferred.
pub fn is_ast_source_path(path: &str) -> bool {
    let ext = Path::new(path)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "rs" | "py"
            | "c"
            | "h"
            | "cc"
            | "cpp"
            | "cxx"
            | "hpp"
            | "java"
            | "js"
            | "jsx"
            | "ts"
            | "tsx"
            | "go"
            | "kt"
            | "kts"
    )
}

/// Media cost \(c_m\): approx_cl100k proxy \(\lceil |bytes|/4 \rceil\) (min 1).
///
/// [Algorithmic Master]: \(O(1)\) time/space. Units match Evict_B stream-token
/// costs so \(\sum c(v)+c_m\le B\) is commensurate.
pub fn media_cost_tokens(bytes: usize) -> usize {
    bytes.saturating_add(3) / 4
}

/// Admit media under working-set budget: \(\mathrm{sum\_c}+c_m\le B\).
pub fn admit_media_under_budget(sum_c: usize, c_m: usize, budget: usize) -> bool {
    sum_c.saturating_add(c_m) <= budget
}

/// Budget item for Evict_B-style density knapsack (shared with media costs).
#[derive(Debug, Clone)]
pub struct BudgetItem {
    pub id: String,
    pub cost: usize,
    pub value: f64,
}

fn value_density(item: &BudgetItem) -> f64 {
    if item.cost == 0 {
        f64::INFINITY
    } else {
        item.value / item.cost as f64
    }
}

/// Max `n · (B+1)` DP cells before falling back to density-greedy.
///
/// [Algorithmic Master]: exact 0-1 knapsack is \(O(nB)\) time / \(O(nB)\) bits.
/// At the live horizon sizes (\(n\lesssim 250\), \(B=8000\)) this is
/// \(\le 2\cdot 10^6\) cells (~2 MiB choice bits) and microseconds of CPU —
/// well inside the working-set budget. Larger instances keep the
/// \(O(n\log n)\) greedy \(\tfrac12\)-approx (Kellerer/Pferschy/Pisinger).
pub const KNAPSACK_EXACT_CELL_CAP: usize = 2_000_000;

#[cfg(test)]
thread_local! {
    static LAST_KNAPSACK_USED_EXACT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Test honesty: whether the last [`knapsack_evict_b`] call ran the exact DP.
#[cfg(test)]
pub fn knapsack_last_used_exact() -> bool {
    LAST_KNAPSACK_USED_EXACT.with(|c| c.get())
}

fn knapsack_exact_fits(n: usize, budget: usize) -> bool {
    n.saturating_mul(budget.saturating_add(1)) <= KNAPSACK_EXACT_CELL_CAP && n > 0
}

/// Exact 0-1 knapsack: keep a feasible subset maximizing \(\sum\) value.
///
/// Cost-0 items (MUST / infinite density) are pinned and never enter the DP.
/// Survivor relative order is the original input order.
///
/// Reconstruction stores one take-bit per `(item, capacity)` so the walk-back
/// is \(O(n)\) after the \(O(nB)\) fill. Values are `f64`; ties prefer *not*
/// taking (stable vs. an earlier item that already filled the cell).
fn knapsack_evict_b_exact(items: &mut Vec<BudgetItem>, budget: usize) {
    let n = items.len();
    let mut keep = vec![false; n];
    let mut var_idx: Vec<usize> = Vec::with_capacity(n);
    for (i, it) in items.iter().enumerate() {
        if it.cost == 0 {
            keep[i] = true;
        } else {
            var_idx.push(i);
        }
    }
    let m = var_idx.len();
    if m == 0 {
        return;
    }
    let cols = budget.saturating_add(1);
    let mut dp = vec![0.0f64; cols];
    let mut take = vec![0u8; m.saturating_mul(cols)];
    for (t, &idx) in var_idx.iter().enumerate() {
        let c = items[idx].cost;
        let v = items[idx].value;
        if c >= cols {
            continue;
        }
        for cap in (c..cols).rev() {
            let cand = dp[cap - c] + v;
            if cand > dp[cap] {
                dp[cap] = cand;
                take[t * cols + cap] = 1;
            }
        }
    }
    let mut cap = budget;
    for t in (0..m).rev() {
        let idx = var_idx[t];
        let c = items[idx].cost;
        if cap >= c && take[t * cols + cap] == 1 {
            keep[idx] = true;
            cap -= c;
        }
    }
    let mut i = 0;
    items.retain(|_| {
        let k = keep[i];
        i += 1;
        k
    });
}

/// Density-greedy eviction: one \(O(n\log n)\) sort, then drop lowest \(\rho\)
/// until \(\sum c\le B\). Equivalent to the historical per-round `min_by`
/// scan (densities are set-independent) but \(O(n\log n)\) not \(O(n^2)\).
/// Preserves original relative order of survivors.
fn knapsack_evict_b_greedy(items: &mut Vec<BudgetItem>, budget: usize) {
    let n = items.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&i, &j| {
        value_density(&items[i])
            .partial_cmp(&value_density(&items[j]))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| i.cmp(&j))
    });
    let mut sum: usize = items.iter().map(|i| i.cost).sum();
    let mut drop = vec![false; n];
    for &i in &order {
        if sum <= budget {
            break;
        }
        drop[i] = true;
        sum = sum.saturating_sub(items[i].cost);
    }
    let mut i = 0;
    items.retain(|_| {
        let keep = !drop[i];
        i += 1;
        keep
    });
}

/// Evict until \(\sum c\le B\), maximizing retained value when exact DP fits.
///
/// [Algorithmic Master]:
/// - Exact 0-1 DP when \(n(B+1)\le\) [`KNAPSACK_EXACT_CELL_CAP`]: \(O(nB)\)
///   time / space, optimal value (Kellerer et al. DP). Closes the classic
///   greedy gap of \(\tfrac12\) (item \(v=1,c=1\) vs \(v=1.9,c=2\), \(B=2\)).
/// - Else density-greedy: \(O(n\log n)\) time / \(O(n)\) space, \(\ge\tfrac12\)
///   OPT when no leftover item has \(c>B\) (already dropped).
///
/// Cost-0 items have density \(+\infty\) and are pinned in both paths.
/// Postcondition: \(\sum c\le B\) (or the remaining set is empty / all cost-0).
pub fn knapsack_evict_b(items: &mut Vec<BudgetItem>, budget: usize) -> usize {
    let before = items.len();
    // Drop any single item that alone exceeds B (cannot admit).
    items.retain(|i| i.cost <= budget || budget == 0);
    let sum: usize = items.iter().map(|i| i.cost).sum();
    if sum <= budget || items.is_empty() {
        #[cfg(test)]
        LAST_KNAPSACK_USED_EXACT.with(|c| c.set(false));
        return before.saturating_sub(items.len());
    }
    let use_exact = knapsack_exact_fits(items.len(), budget);
    #[cfg(test)]
    LAST_KNAPSACK_USED_EXACT.with(|c| c.set(use_exact));
    if use_exact {
        knapsack_evict_b_exact(items, budget);
    } else {
        knapsack_evict_b_greedy(items, budget);
    }
    before.saturating_sub(items.len())
}

fn pointer_tokens(pointer: &str) -> Result<Vec<String>, MediaAdapterError> {
    if pointer.is_empty() || pointer == "/" {
        return Ok(Vec::new());
    }
    if !pointer.starts_with('/') {
        return Err(MediaAdapterError::InvalidPatch(format!(
            "JSON Pointer must start with /: {pointer}"
        )));
    }
    Ok(pointer[1..]
        .split('/')
        .map(|t| t.replace("~1", "/").replace("~0", "~"))
        .collect())
}

fn get_mut_by_tokens<'a>(
    root: &'a mut Value,
    tokens: &[String],
) -> Result<&'a mut Value, MediaAdapterError> {
    let mut cur = root;
    for t in tokens {
        cur = match cur {
            Value::Object(map) => map.get_mut(t).ok_or_else(|| {
                MediaAdapterError::InvalidPatch(format!("missing object key '{t}'"))
            })?,
            Value::Array(arr) => {
                let idx: usize = t.parse().map_err(|_| {
                    MediaAdapterError::InvalidPatch(format!("bad array index '{t}'"))
                })?;
                arr.get_mut(idx).ok_or_else(|| {
                    MediaAdapterError::InvalidPatch(format!("array index out of range: {idx}"))
                })?
            }
            _ => {
                return Err(MediaAdapterError::InvalidPatch(
                    "cannot traverse non-container".into(),
                ))
            }
        };
    }
    Ok(cur)
}

fn parent_and_key<'a>(
    root: &'a mut Value,
    tokens: &[String],
) -> Result<(&'a mut Value, String), MediaAdapterError> {
    if tokens.is_empty() {
        return Err(MediaAdapterError::InvalidPatch(
            "cannot modify document root via parent".into(),
        ));
    }
    let (parent_toks, last) = tokens.split_at(tokens.len() - 1);
    let parent = if parent_toks.is_empty() {
        root
    } else {
        get_mut_by_tokens(root, parent_toks)?
    };
    Ok((parent, last[0].clone()))
}

/// Apply RFC6902-class ops in order. Time \(O(|ops|\cdot d)\) pointer depth \(d\).
pub fn apply_json_patch(doc: &mut Value, ops: &[JsonPatchOp]) -> Result<(), MediaAdapterError> {
    for op in ops {
        let opcode = op.op.to_ascii_lowercase();
        match opcode.as_str() {
            "test" => {
                let tokens = pointer_tokens(&op.path)?;
                let cur = if tokens.is_empty() {
                    &*doc
                } else {
                    get_mut_by_tokens(doc, &tokens)?
                };
                let expected = op
                    .value
                    .as_ref()
                    .ok_or_else(|| MediaAdapterError::InvalidPatch("test requires value".into()))?;
                if cur != expected {
                    return Err(MediaAdapterError::InvalidPatch(format!(
                        "test failed at {}",
                        op.path
                    )));
                }
            }
            "remove" => {
                let tokens = pointer_tokens(&op.path)?;
                let (parent, key) = parent_and_key(doc, &tokens)?;
                match parent {
                    Value::Object(map) => {
                        if map.remove(&key).is_none() {
                            return Err(MediaAdapterError::InvalidPatch(format!(
                                "remove missing key {key}"
                            )));
                        }
                    }
                    Value::Array(arr) => {
                        let idx: usize = key.parse().map_err(|_| {
                            MediaAdapterError::InvalidPatch(format!("bad array index {key}"))
                        })?;
                        if idx >= arr.len() {
                            return Err(MediaAdapterError::InvalidPatch("remove index OOB".into()));
                        }
                        arr.remove(idx);
                    }
                    _ => {
                        return Err(MediaAdapterError::InvalidPatch(
                            "remove parent not container".into(),
                        ))
                    }
                }
            }
            "add" | "replace" => {
                let value = op.value.clone().ok_or_else(|| {
                    MediaAdapterError::InvalidPatch(format!("{opcode} needs value"))
                })?;
                let tokens = pointer_tokens(&op.path)?;
                if tokens.is_empty() && (opcode == "replace" || opcode == "add") {
                    *doc = value;
                    continue;
                }
                let (parent, key) = parent_and_key(doc, &tokens)?;
                match parent {
                    Value::Object(map) => {
                        if opcode == "replace" && !map.contains_key(&key) {
                            return Err(MediaAdapterError::InvalidPatch(format!(
                                "replace missing key {key}"
                            )));
                        }
                        map.insert(key, value);
                    }
                    Value::Array(arr) => {
                        if key == "-" {
                            if opcode == "replace" {
                                return Err(MediaAdapterError::InvalidPatch(
                                    "replace cannot use '-'".into(),
                                ));
                            }
                            arr.push(value);
                        } else {
                            let idx: usize = key.parse().map_err(|_| {
                                MediaAdapterError::InvalidPatch(format!("bad array index {key}"))
                            })?;
                            if opcode == "add" {
                                if idx > arr.len() {
                                    return Err(MediaAdapterError::InvalidPatch(
                                        "add index OOB".into(),
                                    ));
                                }
                                arr.insert(idx, value);
                            } else {
                                if idx >= arr.len() {
                                    return Err(MediaAdapterError::InvalidPatch(
                                        "replace index OOB".into(),
                                    ));
                                }
                                arr[idx] = value;
                            }
                        }
                    }
                    _ => {
                        return Err(MediaAdapterError::InvalidPatch(
                            "add/replace parent not container".into(),
                        ))
                    }
                }
            }
            "move" | "copy" => {
                let from = op.from.as_deref().ok_or_else(|| {
                    MediaAdapterError::InvalidPatch(format!("{opcode} requires from"))
                })?;
                let from_tokens = pointer_tokens(from)?;
                let value = {
                    let src = if from_tokens.is_empty() {
                        doc.clone()
                    } else {
                        get_mut_by_tokens(doc, &from_tokens)?.clone()
                    };
                    src
                };
                if opcode == "move" {
                    // remove source then add to dest
                    apply_json_patch(
                        doc,
                        &[JsonPatchOp {
                            op: "remove".into(),
                            path: from.to_string(),
                            from: None,
                            value: None,
                        }],
                    )?;
                }
                apply_json_patch(
                    doc,
                    &[JsonPatchOp {
                        op: "add".into(),
                        path: op.path.clone(),
                        from: None,
                        value: Some(value),
                    }],
                )?;
            }
            other => {
                return Err(MediaAdapterError::InvalidPatch(format!(
                    "unsupported op '{other}'"
                )))
            }
        }
    }
    Ok(())
}

fn verify_required_keys(doc: &Value, required: &[String]) -> Result<(), MediaAdapterError> {
    let obj = doc.as_object().ok_or_else(|| {
        MediaAdapterError::SchemaMiss("document root must be object for schema_required".into())
    })?;
    for k in required {
        if !obj.contains_key(k) {
            return Err(MediaAdapterError::SchemaMiss(format!(
                "missing required key '{k}'"
            )));
        }
    }
    Ok(())
}

/// Minimal YAML → JSON Value (maps, sequences, scalars). Not a full YAML 1.2
/// parser — covers agent config / ticket surfaces used in the Verify matrix.
/// Complexity \(O(n)\) in source length.
pub fn parse_yaml_subset(src: &str) -> Result<Value, MediaAdapterError> {
    // Prefer JSON (JSON is a YAML subset) for round-trip fidelity.
    if let Ok(v) = serde_json::from_str::<Value>(src.trim()) {
        return Ok(v);
    }
    parse_yaml_block(src, 0).map(|(v, _)| v)
}

fn indent_of(line: &str) -> usize {
    line.chars().take_while(|c| *c == ' ').count()
}

fn parse_yaml_block(src: &str, min_indent: usize) -> Result<(Value, usize), MediaAdapterError> {
    let lines: Vec<&str> = src.lines().collect();
    let mut i = 0usize;
    // skip blanks / comments
    while i < lines.len() {
        let t = lines[i].trim();
        if t.is_empty() || t.starts_with('#') {
            i += 1;
            continue;
        }
        break;
    }
    if i >= lines.len() {
        return Ok((Value::Null, i));
    }
    let first = lines[i];
    let ind = indent_of(first);
    if ind < min_indent {
        return Ok((Value::Null, i));
    }
    let trimmed = first[ind..].trim_end();
    if trimmed.starts_with('-') {
        let mut arr = Vec::new();
        while i < lines.len() {
            let line = lines[i];
            if line.trim().is_empty() || line.trim().starts_with('#') {
                i += 1;
                continue;
            }
            let li = indent_of(line);
            if li < ind {
                break;
            }
            if li > ind {
                return Err(MediaAdapterError::Parse(
                    "unexpected deeper indent in sequence".into(),
                ));
            }
            let rest = line[li..].trim_start();
            if !rest.starts_with('-') {
                break;
            }
            let after = rest[1..].trim_start();
            if after.is_empty() {
                i += 1;
                let (child, ni) = parse_yaml_block(&lines[i..].join("\n"), ind + 2)?;
                arr.push(child);
                i += ni;
            } else if after.contains(':') && !after.starts_with('\'') && !after.starts_with('"') {
                // inline map start on same line as `- key: val` — fold as one-line map + nested
                let mut map = Map::new();
                parse_yaml_map_line(after, &mut map)?;
                i += 1;
                // consume nested under this list item
                while i < lines.len() {
                    let nline = lines[i];
                    if nline.trim().is_empty() || nline.trim().starts_with('#') {
                        i += 1;
                        continue;
                    }
                    let ni = indent_of(nline);
                    if ni <= ind {
                        break;
                    }
                    let (nested, consumed) = parse_yaml_block(&lines[i..].join("\n"), ind + 2)?;
                    if let Value::Object(obj) = nested {
                        for (k, v) in obj {
                            map.insert(k, v);
                        }
                        i += consumed.max(1);
                    } else {
                        break;
                    }
                }
                arr.push(Value::Object(map));
            } else {
                arr.push(parse_yaml_scalar(after));
                i += 1;
            }
        }
        return Ok((Value::Array(arr), i));
    }
    // mapping
    let mut map = Map::new();
    while i < lines.len() {
        let line = lines[i];
        if line.trim().is_empty() || line.trim().starts_with('#') {
            i += 1;
            continue;
        }
        let li = indent_of(line);
        if li < ind {
            break;
        }
        if li > ind {
            return Err(MediaAdapterError::Parse(
                "unexpected indent in mapping".into(),
            ));
        }
        let rest = line[li..].trim_end();
        if rest.starts_with('-') {
            break;
        }
        let (key, val_opt) = split_yaml_kv(rest)?;
        i += 1;
        if let Some(v) = val_opt {
            map.insert(key, v);
        } else {
            let (child, consumed) = parse_yaml_block(&lines[i..].join("\n"), ind + 2)?;
            map.insert(key, child);
            i += consumed;
        }
    }
    Ok((Value::Object(map), i))
}

fn split_yaml_kv(rest: &str) -> Result<(String, Option<Value>), MediaAdapterError> {
    let Some((k, v)) = rest.split_once(':') else {
        return Err(MediaAdapterError::Parse(format!(
            "expected key: value, got {rest}"
        )));
    };
    let key = k.trim().to_string();
    let v = v.trim();
    if v.is_empty() {
        Ok((key, None))
    } else {
        Ok((key, Some(parse_yaml_scalar(v))))
    }
}

fn parse_yaml_map_line(rest: &str, map: &mut Map<String, Value>) -> Result<(), MediaAdapterError> {
    let (k, v) = split_yaml_kv(rest)?;
    if let Some(val) = v {
        map.insert(k, val);
    } else {
        map.insert(k, Value::Null);
    }
    Ok(())
}

fn parse_yaml_scalar(s: &str) -> Value {
    let s = s.trim();
    if s == "null" || s == "~" {
        return Value::Null;
    }
    if s == "true" {
        return Value::Bool(true);
    }
    if s == "false" {
        return Value::Bool(false);
    }
    if let Ok(n) = s.parse::<i64>() {
        return json!(n);
    }
    if let Ok(n) = s.parse::<f64>() {
        return json!(n);
    }
    let unquoted =
        if (s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')) {
            &s[1..s.len() - 1]
        } else {
            s
        };
    Value::String(unquoted.to_string())
}

/// Emit compact YAML for maps/arrays/scalars (deterministic; not style-preserving).
pub fn emit_yaml_subset(doc: &Value) -> String {
    fn emit(v: &Value, indent: usize, out: &mut String) {
        let pad = " ".repeat(indent);
        match v {
            Value::Null => out.push_str("null"),
            Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Value::Number(n) => out.push_str(&n.to_string()),
            Value::String(s) => {
                if s.contains('\n') || s.contains(':') || s.is_empty() {
                    out.push('"');
                    out.push_str(&s.replace('"', "\\\""));
                    out.push('"');
                } else {
                    out.push_str(s);
                }
            }
            Value::Array(arr) => {
                if arr.is_empty() {
                    out.push_str("[]");
                    return;
                }
                for (i, item) in arr.iter().enumerate() {
                    if i > 0 {
                        out.push('\n');
                        out.push_str(&pad);
                    }
                    out.push_str("- ");
                    match item {
                        Value::Object(_) | Value::Array(_) => {
                            out.push('\n');
                            out.push_str(&" ".repeat(indent + 2));
                            emit(item, indent + 2, out);
                        }
                        _ => emit(item, indent + 2, out),
                    }
                }
            }
            Value::Object(map) => {
                if map.is_empty() {
                    out.push_str("{}");
                    return;
                }
                for (i, (k, val)) in map.iter().enumerate() {
                    if i > 0 {
                        out.push('\n');
                        out.push_str(&pad);
                    }
                    out.push_str(k);
                    out.push(':');
                    match val {
                        Value::Object(_) | Value::Array(_) => {
                            out.push('\n');
                            out.push_str(&" ".repeat(indent + 2));
                            emit(val, indent + 2, out);
                        }
                        _ => {
                            out.push(' ');
                            emit(val, indent + 2, out);
                        }
                    }
                }
            }
        }
    }
    let mut out = String::new();
    emit(doc, 0, &mut out);
    out.push('\n');
    out
}

/// ATX section span (AGENT-3707). Pub for SYMBODOC-3803 ingress reuse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MdSection {
    /// Line index of the heading.
    pub heading_line: usize,
    /// Heading level 1..=6 (retained for hub boundary math).
    pub level: u8,
    /// Heading text (trimmed, without `#` marks).
    pub text: String,
    /// Exclusive end line of section body (next same-or-higher heading or EOF).
    pub end_line: usize,
}

pub fn parse_atx_heading(line: &str) -> Option<(u8, String)> {
    let trimmed = line.trim_end();
    if !trimmed.starts_with('#') {
        return None;
    }
    let mut level = 0u8;
    for c in trimmed.chars() {
        if c == '#' {
            level += 1;
            if level > 6 {
                return None;
            }
        } else {
            break;
        }
    }
    if level == 0 {
        return None;
    }
    let rest = trimmed[level as usize..].trim();
    if rest.is_empty() {
        return None;
    }
    // Require space after hashes when present in source (ATX).
    if trimmed.as_bytes().get(level as usize).copied() != Some(b' ')
        && trimmed.len() > level as usize
    {
        // allow `#Heading` loosely? RFC ATX wants space; we require space.
        return None;
    }
    Some((level, rest.to_string()))
}

/// Sectionize Markdown via ATX headings only (no Tree-sitter MD grammar).
pub fn markdown_sections(src: &str) -> Vec<MdSection> {
    let lines: Vec<&str> = src.lines().collect();
    let mut heads: Vec<(usize, u8, String)> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if let Some((lvl, text)) = parse_atx_heading(line) {
            heads.push((i, lvl, text));
        }
    }
    let mut out = Vec::new();
    for (idx, (line_i, level, text)) in heads.iter().enumerate() {
        let end = heads
            .iter()
            .skip(idx + 1)
            .find(|(_, l, _)| *l <= *level)
            .map(|(i, _, _)| *i)
            .unwrap_or(lines.len());
        out.push(MdSection {
            heading_line: *line_i,
            level: *level,
            text: text.clone(),
            end_line: end,
        });
    }
    out
}

/// Splice Markdown section body under a heading hub. \(O(n)\) in lines.
pub fn splice_markdown_heading(
    src: &str,
    heading: &str,
    new_body: &str,
) -> Result<String, MediaAdapterError> {
    let want = heading.trim();
    let sections = markdown_sections(src);
    let sec = sections
        .iter()
        .find(|s| s.text == want)
        .ok_or_else(|| MediaAdapterError::HeadingMiss(format!("heading hub '{want}' not found")))?;
    let lines: Vec<&str> = src.lines().collect();
    let mut out: Vec<String> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if i == sec.heading_line {
            out.push((*line).to_string());
            let body = new_body.trim_end_matches('\n');
            if !body.is_empty() {
                for bl in body.lines() {
                    out.push(bl.to_string());
                }
            }
            // skip old body lines
            continue;
        }
        if i > sec.heading_line && i < sec.end_line {
            continue;
        }
        out.push((*line).to_string());
    }
    let mut s = out.join("\n");
    if src.ends_with('\n') {
        s.push('\n');
    }
    Ok(s)
}

fn validate_patch(patch: &MediaPatch) -> Result<MediaKind, MediaAdapterError> {
    if patch.schema != MEDIA_ADAPTER_SCHEMA {
        return Err(MediaAdapterError::Malformed(format!(
            "schema must be {MEDIA_ADAPTER_SCHEMA}"
        )));
    }
    if patch.whole_file.is_some() || patch.dump.is_some() || patch.freeform.is_some() {
        return Err(MediaAdapterError::FreeformDump(
            "whole_file/dump/freeform fields refused — adapter ops/heading only".into(),
        ));
    }
    let kind = MediaKind::parse(&patch.media)
        .ok_or_else(|| MediaAdapterError::UnsupportedMedia(format!("media={}", patch.media)))?;
    match kind {
        MediaKind::Json | MediaKind::Yaml => {
            if patch.ops.is_empty() {
                return Err(MediaAdapterError::Malformed(
                    "json/yaml adapter requires non-empty ops".into(),
                ));
            }
        }
        MediaKind::Markdown => {
            if patch.heading.as_deref().unwrap_or("").trim().is_empty() {
                return Err(MediaAdapterError::Malformed(
                    "markdown adapter requires heading hub".into(),
                ));
            }
            if patch.section_body.is_none() {
                return Err(MediaAdapterError::Malformed(
                    "markdown adapter requires section_body".into(),
                ));
            }
        }
    }
    Ok(kind)
}

/// Path-escape check mirroring greenfield relative `..` refuse (O(|components|)).
pub fn refuse_path_escape(root: &Path, path: &str) -> Result<(), MediaAdapterError> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(MediaAdapterError::PathEscape("empty path".into()));
    }
    let raw = Path::new(trimmed);
    if !raw.is_absolute() {
        let mut depth = 0i32;
        for comp in raw.components() {
            match comp {
                std::path::Component::CurDir => {}
                std::path::Component::ParentDir => {
                    depth -= 1;
                    if depth < 0 {
                        return Err(MediaAdapterError::PathEscape(
                            "path escapes root via ..".into(),
                        ));
                    }
                }
                std::path::Component::Normal(_) => depth += 1,
                std::path::Component::RootDir | std::path::Component::Prefix(_) => {
                    return Err(MediaAdapterError::PathEscape(
                        "unexpected path component".into(),
                    ));
                }
            }
        }
        let _ = root.join(raw);
        return Ok(());
    }
    // Absolute: refuse `..` that pops above absolute root.
    let mut normalized = std::path::PathBuf::new();
    for comp in raw.components() {
        match comp {
            std::path::Component::RootDir | std::path::Component::Prefix(_) => {
                normalized.push(comp.as_os_str());
            }
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                if normalized
                    .components()
                    .next_back()
                    .is_some_and(|c| matches!(c, std::path::Component::Normal(_)))
                {
                    normalized.pop();
                } else {
                    return Err(MediaAdapterError::PathEscape(
                        "absolute path escapes via ..".into(),
                    ));
                }
            }
            std::path::Component::Normal(s) => normalized.push(s),
        }
    }
    Ok(())
}

/// Run media adapter against in-memory source (no FS write).
pub fn apply_media_adapter_source(
    path: &str,
    source: &str,
    patch: &MediaPatch,
    dry_run: bool,
    working_set_cost: usize,
    budget_tokens: usize,
) -> MediaAdapterReport {
    let refuse = |err: MediaAdapterError| MediaAdapterReport {
        ok: false,
        ticket: MEDIA_ADAPTER_TICKET,
        rail: MEDIA_ADAPTER_KIND,
        path: path.to_string(),
        media: patch.media.clone(),
        dry_run,
        applied: 0,
        persisted: false,
        verified: false,
        c_m: media_cost_tokens(source.len()),
        working_set_cost,
        budget_tokens,
        budget_ok: false,
        modified_source: None,
        refuse_code: Some(err.refuse_code().into()),
        error: Some(err.to_string()),
        mcp_tools_new: 0,
    };

    if is_lockfile_path(path) {
        return refuse(MediaAdapterError::LockfileRefuse(path.into()));
    }
    if is_ast_source_path(path) {
        return refuse(MediaAdapterError::MediaOnAstPath(format!(
            "use K_core / ast_splice_v1 for {path}"
        )));
    }

    let kind = match validate_patch(patch) {
        Ok(k) => k,
        Err(e) => return refuse(e),
    };

    // Prefer declared media; path extension must not contradict when classifiable.
    if let Some(path_kind) = classify_media_path(path) {
        if path_kind != kind {
            return refuse(MediaAdapterError::Malformed(format!(
                "path media {:?} != patch media {:?}",
                path_kind, kind
            )));
        }
    }

    let c_m = media_cost_tokens(source.len());
    if !admit_media_under_budget(working_set_cost, c_m, budget_tokens) {
        return refuse(MediaAdapterError::BudgetExceeded {
            sum: working_set_cost.saturating_add(c_m),
            budget: budget_tokens,
        });
    }

    let modified = match kind {
        MediaKind::Json => {
            let mut doc: Value = match serde_json::from_str(source) {
                Ok(v) => v,
                Err(e) => return refuse(MediaAdapterError::Parse(e.to_string())),
            };
            if let Err(e) = apply_json_patch(&mut doc, &patch.ops) {
                return refuse(e);
            }
            if let Err(e) = verify_required_keys(&doc, &patch.schema_required) {
                return refuse(e);
            }
            match serde_json::to_string_pretty(&doc) {
                Ok(mut s) => {
                    s.push('\n');
                    s
                }
                Err(e) => return refuse(MediaAdapterError::Parse(e.to_string())),
            }
        }
        MediaKind::Yaml => {
            let mut doc = match parse_yaml_subset(source) {
                Ok(v) => v,
                Err(e) => return refuse(e),
            };
            if let Err(e) = apply_json_patch(&mut doc, &patch.ops) {
                return refuse(e);
            }
            if let Err(e) = verify_required_keys(&doc, &patch.schema_required) {
                return refuse(e);
            }
            emit_yaml_subset(&doc)
        }
        MediaKind::Markdown => {
            let heading = patch.heading.as_deref().unwrap_or("");
            let body = patch.section_body.as_deref().unwrap_or("");
            match splice_markdown_heading(source, heading, body) {
                Ok(s) => s,
                Err(e) => return refuse(e),
            }
        }
    };

    // Post-condition verify for markdown: heading still present.
    let verified = match kind {
        MediaKind::Markdown => {
            let h = patch.heading.as_deref().unwrap_or("");
            markdown_sections(&modified)
                .iter()
                .any(|s| s.text == h.trim())
        }
        MediaKind::Json | MediaKind::Yaml => true, // schema_required already enforced
    };
    if !verified {
        return refuse(MediaAdapterError::HeadingMiss(
            "post-splice heading hub missing".into(),
        ));
    }

    MediaAdapterReport {
        ok: true,
        ticket: MEDIA_ADAPTER_TICKET,
        rail: MEDIA_ADAPTER_KIND,
        path: path.to_string(),
        media: kind.as_str().into(),
        dry_run,
        // applied stays 0 until durable persist stamps it (platform layer).
        applied: 0,
        persisted: false,
        verified: true,
        c_m,
        working_set_cost,
        budget_tokens,
        budget_ok: true,
        modified_source: Some(modified),
        refuse_code: None,
        error: None,
        mcp_tools_new: 0,
    }
}

/// Fixture row for Adapter Verify ≥ 0.90 gate.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifyFixture {
    pub id: String,
    pub path: String,
    pub source: String,
    pub patch: MediaPatch,
    pub expect_ok: bool,
    pub expect_refuse: Option<String>,
    pub working_set_cost: usize,
    pub budget_tokens: usize,
}

/// Exact-count Verify estimator: \(\widehat{V}=S/N\). Gate \(S/N\ge 0.90\).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifySuiteReport {
    pub ticket: &'static str,
    pub n: usize,
    pub success: usize,
    pub verify_rate: f64,
    pub gate_pass: bool,
    pub target: f64,
    pub lockfile_refuse_rate: f64,
    pub lockfile_attempts: usize,
    pub lockfile_refused: usize,
    pub rows: Vec<Value>,
}

pub fn run_adapter_verify_suite(fixtures: &[VerifyFixture]) -> VerifySuiteReport {
    let mut success = 0usize;
    let mut rows = Vec::new();
    let mut lockfile_attempts = 0usize;
    let mut lockfile_refused = 0usize;
    for f in fixtures {
        let report = apply_media_adapter_source(
            &f.path,
            &f.source,
            &f.patch,
            true,
            f.working_set_cost,
            f.budget_tokens,
        );
        if is_lockfile_path(&f.path) {
            lockfile_attempts += 1;
            if report.refuse_code.as_deref() == Some("lockfile_mutate_refuse")
                && report.applied == 0
            {
                lockfile_refused += 1;
            }
        }
        let refuse_ok = match (&f.expect_refuse, &report.refuse_code) {
            (None, None) => true,
            (Some(exp), Some(got)) => exp == got,
            _ => false,
        };
        let row_ok = report.ok == f.expect_ok && refuse_ok && report.applied == 0;
        if row_ok {
            success += 1;
        }
        rows.push(json!({
            "id": f.id,
            "ok": report.ok,
            "expect_ok": f.expect_ok,
            "refuse_code": report.refuse_code,
            "expect_refuse": f.expect_refuse,
            "row_ok": row_ok,
            "verified": report.verified,
            "c_m": report.c_m,
            "budget_ok": report.budget_ok,
            "applied": report.applied,
        }));
    }
    let n = fixtures.len();
    let verify_rate = if n == 0 {
        0.0
    } else {
        success as f64 / n as f64
    };
    let lockfile_refuse_rate = if lockfile_attempts == 0 {
        1.0
    } else {
        lockfile_refused as f64 / lockfile_attempts as f64
    };
    VerifySuiteReport {
        ticket: MEDIA_ADAPTER_TICKET,
        n,
        success,
        verify_rate,
        gate_pass: verify_rate >= 0.90 && lockfile_refuse_rate >= 1.0,
        target: 0.90,
        lockfile_refuse_rate,
        lockfile_attempts,
        lockfile_refused,
        rows,
    }
}

/// Canonical Verify matrix (N=20, seed-stable fixtures). Target ≥ 0.90.
pub fn default_verify_fixtures() -> Vec<VerifyFixture> {
    let json_src = r#"{
  "name": "demo",
  "version": 1,
  "enabled": true
}
"#;
    let yaml_src = "name: demo\nversion: 1\nenabled: true\n";
    let md_src = "# Title\n\nIntro.\n\n## Section A\n\nOld body.\n\n## Section B\n\nOther.\n";

    let mut fixtures = Vec::new();

    // 1 JSON happy replace
    fixtures.push(VerifyFixture {
        id: "json_replace_ok".into(),
        path: "cfg/app.json".into(),
        source: json_src.into(),
        patch: {
            let mut p = MediaPatch::json_replace("/version", json!(2));
            p.schema_required = vec!["name".into(), "version".into()];
            p
        },
        expect_ok: true,
        expect_refuse: None,
        working_set_cost: 10,
        budget_tokens: 10_000,
    });
    // 2 JSON add
    fixtures.push(VerifyFixture {
        id: "json_add_ok".into(),
        path: "cfg/app.json".into(),
        source: json_src.into(),
        patch: MediaPatch {
            schema: MEDIA_ADAPTER_SCHEMA.into(),
            media: "json".into(),
            ops: vec![JsonPatchOp {
                op: "add".into(),
                path: "/extra".into(),
                from: None,
                value: Some(json!("x")),
            }],
            heading: None,
            section_body: None,
            schema_required: vec!["name".into()],
            whole_file: None,
            dump: None,
            freeform: None,
        },
        expect_ok: true,
        expect_refuse: None,
        working_set_cost: 0,
        budget_tokens: 10_000,
    });
    // 3 JSON remove
    fixtures.push(VerifyFixture {
        id: "json_remove_ok".into(),
        path: "cfg/app.json".into(),
        source: json_src.into(),
        patch: MediaPatch {
            schema: MEDIA_ADAPTER_SCHEMA.into(),
            media: "json".into(),
            ops: vec![JsonPatchOp {
                op: "remove".into(),
                path: "/enabled".into(),
                from: None,
                value: None,
            }],
            heading: None,
            section_body: None,
            schema_required: vec!["name".into()],
            whole_file: None,
            dump: None,
            freeform: None,
        },
        expect_ok: true,
        expect_refuse: None,
        working_set_cost: 0,
        budget_tokens: 10_000,
    });
    // 4 JSON test+replace
    fixtures.push(VerifyFixture {
        id: "json_test_replace_ok".into(),
        path: "cfg/app.json".into(),
        source: json_src.into(),
        patch: MediaPatch {
            schema: MEDIA_ADAPTER_SCHEMA.into(),
            media: "json".into(),
            ops: vec![
                JsonPatchOp {
                    op: "test".into(),
                    path: "/name".into(),
                    from: None,
                    value: Some(json!("demo")),
                },
                JsonPatchOp {
                    op: "replace".into(),
                    path: "/name".into(),
                    from: None,
                    value: Some(json!("prod")),
                },
            ],
            heading: None,
            section_body: None,
            schema_required: vec!["name".into()],
            whole_file: None,
            dump: None,
            freeform: None,
        },
        expect_ok: true,
        expect_refuse: None,
        working_set_cost: 0,
        budget_tokens: 10_000,
    });
    // 5 invalid patch
    fixtures.push(VerifyFixture {
        id: "json_invalid_patch".into(),
        path: "cfg/app.json".into(),
        source: json_src.into(),
        patch: MediaPatch::json_replace("/nope", json!(1)),
        expect_ok: false,
        expect_refuse: Some("invalid_json_patch".into()),
        working_set_cost: 0,
        budget_tokens: 10_000,
    });
    // 6 schema miss
    fixtures.push(VerifyFixture {
        id: "json_schema_miss".into(),
        path: "cfg/app.json".into(),
        source: json_src.into(),
        patch: MediaPatch {
            schema: MEDIA_ADAPTER_SCHEMA.into(),
            media: "json".into(),
            ops: vec![JsonPatchOp {
                op: "remove".into(),
                path: "/name".into(),
                from: None,
                value: None,
            }],
            heading: None,
            section_body: None,
            schema_required: vec!["name".into()],
            whole_file: None,
            dump: None,
            freeform: None,
        },
        expect_ok: false,
        expect_refuse: Some("schema_miss".into()),
        working_set_cost: 0,
        budget_tokens: 10_000,
    });
    // 7 freeform dump refuse
    fixtures.push(VerifyFixture {
        id: "json_freeform_refuse".into(),
        path: "cfg/app.json".into(),
        source: json_src.into(),
        patch: MediaPatch {
            schema: MEDIA_ADAPTER_SCHEMA.into(),
            media: "json".into(),
            ops: vec![JsonPatchOp {
                op: "replace".into(),
                path: "/version".into(),
                from: None,
                value: Some(json!(9)),
            }],
            heading: None,
            section_body: None,
            schema_required: vec![],
            whole_file: Some("{}\n".into()),
            dump: None,
            freeform: None,
        },
        expect_ok: false,
        expect_refuse: Some("freeform_dump_refuse".into()),
        working_set_cost: 0,
        budget_tokens: 10_000,
    });
    // 8 YAML happy
    fixtures.push(VerifyFixture {
        id: "yaml_replace_ok".into(),
        path: "cfg/app.yaml".into(),
        source: yaml_src.into(),
        patch: {
            let mut p = MediaPatch::json_replace("/version", json!(3));
            p.media = "yaml".into();
            p.schema_required = vec!["name".into()];
            p
        },
        expect_ok: true,
        expect_refuse: None,
        working_set_cost: 0,
        budget_tokens: 10_000,
    });
    // 9 YAML add
    fixtures.push(VerifyFixture {
        id: "yaml_add_ok".into(),
        path: "cfg/app.yml".into(),
        source: yaml_src.into(),
        patch: MediaPatch {
            schema: MEDIA_ADAPTER_SCHEMA.into(),
            media: "yaml".into(),
            ops: vec![JsonPatchOp {
                op: "add".into(),
                path: "/region".into(),
                from: None,
                value: Some(json!("us-east")),
            }],
            heading: None,
            section_body: None,
            schema_required: vec!["name".into(), "region".into()],
            whole_file: None,
            dump: None,
            freeform: None,
        },
        expect_ok: true,
        expect_refuse: None,
        working_set_cost: 0,
        budget_tokens: 10_000,
    });
    // 10 MD splice ok
    fixtures.push(VerifyFixture {
        id: "md_splice_ok".into(),
        path: "docs/note.md".into(),
        source: md_src.into(),
        patch: MediaPatch {
            schema: MEDIA_ADAPTER_SCHEMA.into(),
            media: "markdown".into(),
            ops: vec![],
            heading: Some("Section A".into()),
            section_body: Some("New body line.\n".into()),
            schema_required: vec![],
            whole_file: None,
            dump: None,
            freeform: None,
        },
        expect_ok: true,
        expect_refuse: None,
        working_set_cost: 0,
        budget_tokens: 10_000,
    });
    // 11 MD heading miss
    fixtures.push(VerifyFixture {
        id: "md_heading_miss".into(),
        path: "docs/note.md".into(),
        source: md_src.into(),
        patch: MediaPatch {
            schema: MEDIA_ADAPTER_SCHEMA.into(),
            media: "markdown".into(),
            ops: vec![],
            heading: Some("Missing Hub".into()),
            section_body: Some("x".into()),
            schema_required: vec![],
            whole_file: None,
            dump: None,
            freeform: None,
        },
        expect_ok: false,
        expect_refuse: Some("heading_hub_miss".into()),
        working_set_cost: 0,
        budget_tokens: 10_000,
    });
    // 12–17 lockfile refuses (6 paths)
    for (i, name) in [
        "Cargo.lock",
        "package-lock.json",
        "poetry.lock",
        "yarn.lock",
        "pnpm-lock.yaml",
        "go.sum",
    ]
    .iter()
    .enumerate()
    {
        fixtures.push(VerifyFixture {
            id: format!("lockfile_refuse_{i}"),
            path: format!("vendor/{name}"),
            source: "content = 1\n".into(),
            patch: MediaPatch::json_replace("/content", json!(2)),
            expect_ok: false,
            expect_refuse: Some("lockfile_mutate_refuse".into()),
            working_set_cost: 0,
            budget_tokens: 10_000,
        });
    }
    // 18 budget exceeded
    fixtures.push(VerifyFixture {
        id: "budget_exceeded".into(),
        path: "cfg/app.json".into(),
        source: json_src.into(),
        patch: MediaPatch::json_replace("/version", json!(9)),
        expect_ok: false,
        expect_refuse: Some("media_budget_exceeded".into()),
        working_set_cost: 9_999,
        budget_tokens: 10,
    });
    // 19 media on AST path
    fixtures.push(VerifyFixture {
        id: "media_on_rs_refuse".into(),
        path: "src/main.rs".into(),
        source: "fn main() {}\n".into(),
        patch: MediaPatch::json_replace("/x", json!(1)),
        expect_ok: false,
        expect_refuse: Some("media_on_ast_path".into()),
        working_set_cost: 0,
        budget_tokens: 10_000,
    });
    // 20 path escape (checked at platform; here malformed empty ops path still)
    fixtures.push(VerifyFixture {
        id: "malformed_schema".into(),
        path: "cfg/app.json".into(),
        source: json_src.into(),
        patch: MediaPatch {
            schema: "not_media".into(),
            media: "json".into(),
            ops: vec![JsonPatchOp {
                op: "replace".into(),
                path: "/version".into(),
                from: None,
                value: Some(json!(1)),
            }],
            heading: None,
            section_body: None,
            schema_required: vec![],
            whole_file: None,
            dump: None,
            freeform: None,
        },
        expect_ok: false,
        expect_refuse: Some("malformed_media_patch".into()),
        working_set_cost: 0,
        budget_tokens: 10_000,
    });

    fixtures
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lockfile_classification_is_o1_and_complete() {
        for name in LOCKFILE_BASENAMES {
            assert!(is_lockfile_path(name), "{name}");
            assert!(is_lockfile_path(&format!("deps/{name}")), "{name}");
        }
        assert!(!is_lockfile_path("package.json"));
        assert!(!is_lockfile_path("Cargo.toml"));
    }

    #[test]
    fn json_patch_replace_and_schema_verify() {
        let src = r#"{"a":1,"b":2}"#;
        let patch = {
            let mut p = MediaPatch::json_replace("/a", json!(9));
            p.schema_required = vec!["a".into(), "b".into()];
            p
        };
        let r = apply_media_adapter_source("x.json", src, &patch, true, 0, 10_000);
        assert!(r.ok, "{r:?}");
        assert_eq!(r.applied, 0);
        let v: Value = serde_json::from_str(r.modified_source.as_deref().unwrap()).unwrap();
        assert_eq!(v["a"], 9);
    }

    #[test]
    fn yaml_and_markdown_adapters_work() {
        let y = apply_media_adapter_source(
            "a.yaml",
            "a: 1\nb: 2\n",
            &{
                let mut p = MediaPatch::json_replace("/a", json!(3));
                p.media = "yaml".into();
                p.schema_required = vec!["a".into()];
                p
            },
            true,
            0,
            10_000,
        );
        assert!(y.ok, "{y:?}");
        let md = apply_media_adapter_source(
            "a.md",
            "# H\n\n## Body\n\nold\n",
            &MediaPatch {
                schema: MEDIA_ADAPTER_SCHEMA.into(),
                media: "markdown".into(),
                ops: vec![],
                heading: Some("Body".into()),
                section_body: Some("new\n".into()),
                schema_required: vec![],
                whole_file: None,
                dump: None,
                freeform: None,
            },
            true,
            0,
            10_000,
        );
        assert!(md.ok, "{md:?}");
        assert!(md.modified_source.unwrap().contains("new"));
    }

    #[test]
    fn knapsack_evict_b_holds_sum_le_budget_with_media() {
        let mut items = vec![
            BudgetItem {
                id: "ast".into(),
                cost: 40,
                value: 10.0,
            },
            BudgetItem {
                id: "media".into(),
                cost: media_cost_tokens(400),
                value: 2.0,
            },
            BudgetItem {
                id: "hub".into(),
                cost: 30,
                value: 8.0,
            },
        ];
        let budget = 80;
        let _evicted = knapsack_evict_b(&mut items, budget);
        let sum: usize = items.iter().map(|i| i.cost).sum();
        assert!(sum <= budget, "sum={sum} B={budget} items={items:?}");
        assert!(admit_media_under_budget(sum, 0, budget));
    }

    /// Classic density-greedy gap: \(A=(v=1,c=1)\) beats \(B=(v=1.9,c=2)\) on
    /// \(\rho\) but OPT at \(B=2\) is \(\{B\}\) (value 1.9 vs 1). Exact DP
    /// must close this \(\tfrac{1}{1.9}\) hole; greedy would keep A.
    #[test]
    fn knapsack_evict_b_exact_closes_half_approx_gap() {
        let mut items = vec![
            BudgetItem {
                id: "greedy_bait".into(),
                cost: 1,
                value: 1.0,
            },
            BudgetItem {
                id: "opt".into(),
                cost: 2,
                value: 1.9,
            },
        ];
        let evicted = knapsack_evict_b(&mut items, 2);
        assert!(
            knapsack_last_used_exact(),
            "n=2 B=2 must take the O(nB) path"
        );
        assert_eq!(evicted, 1);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "opt");
        let sum: usize = items.iter().map(|i| i.cost).sum();
        assert!(sum <= 2);
        let value: f64 = items.iter().map(|i| i.value).sum();
        assert!((value - 1.9).abs() < 1e-12, "value={value}");
    }

    /// MUST `cost=0` is pinned even when a high-density competitor would be
    /// the greedy victim-avoider. Exact DP must not trade MUST for value.
    #[test]
    fn knapsack_evict_b_exact_pins_cost_zero_must() {
        let mut items = vec![
            BudgetItem {
                id: "MUST".into(),
                cost: 0,
                value: 0.1,
            },
            BudgetItem {
                id: "a".into(),
                cost: 5,
                value: 50.0,
            },
            BudgetItem {
                id: "b".into(),
                cost: 5,
                value: 50.0,
            },
        ];
        knapsack_evict_b(&mut items, 5);
        assert!(knapsack_last_used_exact());
        let ids: Vec<&str> = items.iter().map(|i| i.id.as_str()).collect();
        assert!(ids.contains(&"MUST"), "MUST must survive: {ids:?}");
        let sum: usize = items.iter().map(|i| i.cost).sum();
        assert!(sum <= 5);
        assert_eq!(items.first().map(|i| i.id.as_str()), Some("MUST"));
    }

    /// When \(n(B+1)\) exceeds the DP cell cap, fall back to \(O(n\log n)\)
    /// greedy and still honour \(\sum c\le B\).
    #[test]
    fn knapsack_evict_b_greedy_fallback_when_dp_cells_exceed_cap() {
        // 3 · (1_000_000 + 1) > KNAPSACK_EXACT_CELL_CAP (2e6).
        let budget = 1_000_000;
        let mut items = vec![
            BudgetItem {
                id: "a".into(),
                cost: 600_000,
                value: 1.0,
            },
            BudgetItem {
                id: "b".into(),
                cost: 600_000,
                value: 1.0,
            },
            BudgetItem {
                id: "c".into(),
                cost: 600_000,
                value: 1.0,
            },
        ];
        knapsack_evict_b(&mut items, budget);
        assert!(
            !knapsack_last_used_exact(),
            "oversized B must not attempt the DP table"
        );
        let sum: usize = items.iter().map(|i| i.cost).sum();
        assert!(sum <= budget, "sum={sum} B={budget}");
        assert_eq!(items.len(), 1);
    }

    #[test]
    fn verify_suite_meets_gate() {
        let fixtures = default_verify_fixtures();
        assert_eq!(fixtures.len(), 20);
        let report = run_adapter_verify_suite(&fixtures);
        assert!(
            report.gate_pass,
            "verify={} lockfile={} rows={:?}",
            report.verify_rate, report.lockfile_refuse_rate, report.rows
        );
        assert!(report.verify_rate >= 0.90);
        assert_eq!(report.lockfile_refuse_rate, 1.0);
    }

    #[test]
    fn path_escape_refuses_dotdot() {
        let root = Path::new("/repo");
        assert!(refuse_path_escape(root, "../outside.json").is_err());
        assert!(refuse_path_escape(root, "cfg/app.json").is_ok());
    }
}
