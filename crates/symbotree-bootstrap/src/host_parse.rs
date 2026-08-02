//! BOOTSTRAP-701: Stage 1 Inception Phase (Host Parse).
//!
//! Walks the active Symbotree Rust/C++ tree, fans parses through the
//! PARSER-103 worker pool, upserts into the CACHE-201 SQLite AST graph, and
//! verifies that every internal function and memory-pointer site maps to a
//! durable \(H_{node}\). A parity check compares raw source line/function
//! counts against the generated AST metrics.

use anyhow::{bail, Context, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use symbotree_cache::AstCache;
use symbotree_core::{AstNode, Language, MaskPolicy, NodeHash, ParseResult};
use symbotree_parser::{contains_error_or_missing, ParseJob, ParserWorkerPool, WorkerPoolConfig};
use symbotree_stream::{is_memory_allocation_name, serialize_parse, IntentOp, StreamOptions};
use tracing::{info, warn};

/// Directory names skipped while discovering host sources.
pub const DEFAULT_HOST_SKIP_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    "build",
    ".symbotree",
    "third_party",
    ".venv",
    "venv",
    "__pycache__",
    ".cursor",
];

/// File extensions treated as host Rust/C++ architecture sources.
pub const HOST_SOURCE_EXTENSIONS: &[&str] =
    &["rs", "c", "cc", "cpp", "cxx", "h", "hpp", "hh", "hxx"];

/// Relative roots scanned for Stage 1 host parse (architecture + fixtures).
const DEFAULT_HOST_ROOTS: &[&str] = &["crates", "tests/benchmarks", "samples"];

/// Options for [`host_parse`] / [`host_parse_repo`].
#[derive(Debug, Clone)]
pub struct HostParseOptions {
    /// PARSER-103 worker pool thread count (`None` → env / CPU default).
    pub threads: Option<usize>,
    /// Persist ASTs into the provided [`AstCache`].
    pub cache_write: bool,
    /// Require zero ERROR/MISSING nodes (BOOTSTRAP-701 DoD).
    pub require_error_free: bool,
    /// Require raw↔AST line/function parity (BOOTSTRAP-701 DoD).
    pub require_parity: bool,
    /// Directory names to skip during discovery.
    pub skip_dirs: Vec<String>,
    /// Relative roots under the repo to scan (`crates`, `samples`, …).
    pub roots: Vec<String>,
    /// When non-empty, parse exactly these repo-relative paths instead of
    /// walking [`Self::roots`] (AUTONOMY-1503 fixture subset).
    pub explicit_files: Vec<PathBuf>,
}

impl Default for HostParseOptions {
    fn default() -> Self {
        Self {
            threads: None,
            cache_write: true,
            require_error_free: true,
            require_parity: true,
            skip_dirs: DEFAULT_HOST_SKIP_DIRS
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            roots: DEFAULT_HOST_ROOTS
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            explicit_files: Vec::new(),
        }
    }
}

/// Kind of architecture entity mapped onto an \(H_{node}\).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MappedEntityKind {
    Function,
    MemoryPointer,
}

/// One function or memory-pointer site correlated to a static \(H_{node}\).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MappedEntity {
    pub path: String,
    pub name: String,
    pub kind: MappedEntityKind,
    pub node_id: u64,
    pub node_hash: NodeHash,
    pub ast_kind: String,
}

/// Per-file parity between raw source metrics and the generated AST.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FileParity {
    pub path: String,
    pub language: String,
    pub raw_line_count: usize,
    pub ast_line_count: usize,
    pub raw_function_count: usize,
    pub ast_function_count: usize,
    pub ast_node_count: usize,
    pub error_free: bool,
    pub root_covers_source: bool,
    pub functions_mapped: usize,
    pub memory_pointers_mapped: usize,
    pub parity_ok: bool,
}

/// Aggregate Stage 1 host-parse report.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostParseReport {
    pub root: String,
    pub files_discovered: usize,
    pub files_parsed: usize,
    pub files_failed: usize,
    pub error_nodes: usize,
    pub total_raw_lines: usize,
    pub total_ast_lines: usize,
    pub total_raw_functions: usize,
    pub total_ast_functions: usize,
    pub total_ast_nodes: usize,
    pub functions_mapped: usize,
    pub memory_pointers_mapped: usize,
    pub parity_ok: bool,
    pub error_free: bool,
    pub hashes_faithful: bool,
    pub ok: bool,
    pub detail: String,
    pub files: Vec<FileParity>,
    pub mapped: Vec<MappedEntity>,
}

/// Discover relative Rust/C++ host source paths under `root`.
pub fn discover_host_sources(root: &Path, options: &HostParseOptions) -> Result<Vec<PathBuf>> {
    if !root.is_dir() {
        bail!("host repository root not found: {}", root.display());
    }
    if !options.explicit_files.is_empty() {
        let mut out = Vec::new();
        for rel in &options.explicit_files {
            let abs = if rel.is_absolute() {
                rel.clone()
            } else {
                root.join(rel)
            };
            if !abs.is_file() {
                continue;
            }
            let rel = abs
                .strip_prefix(root)
                .unwrap_or(abs.as_path())
                .to_path_buf();
            let language = Language::from_path(rel.to_string_lossy().as_ref());
            // Fixture subsets may include non-Rust/C++ samples (e.g. Go ASG);
            // host-parse only ingests Rust/C++ for H_node fidelity.
            if !matches!(language, Language::Rust | Language::Cpp) {
                continue;
            }
            out.push(rel);
        }
        out.sort();
        out.dedup();
        return Ok(out);
    }
    let skip: HashSet<&str> = options.skip_dirs.iter().map(String::as_str).collect();
    let mut out = Vec::new();
    for rel_root in &options.roots {
        let dir = root.join(rel_root);
        if !dir.is_dir() {
            continue;
        }
        walk_host_sources(root, &dir, &skip, &mut out)?;
    }
    // Also ingest top-level Rust workspace manifests' sibling sources only via
    // the configured roots; keep discovery deterministic.
    out.sort();
    out.dedup();
    Ok(out)
}

fn walk_host_sources(
    repo_root: &Path,
    dir: &Path,
    skip: &HashSet<&str>,
    out: &mut Vec<PathBuf>,
) -> Result<()> {
    for entry in
        fs::read_dir(dir).with_context(|| format!("reading directory {}", dir.display()))?
    {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            if skip.contains(name) || name.starts_with('.') {
                continue;
            }
            walk_host_sources(repo_root, &path, skip, out)?;
            continue;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        let ext_l = ext.to_ascii_lowercase();
        if !HOST_SOURCE_EXTENSIONS.contains(&ext_l.as_str()) {
            continue;
        }
        let language = Language::from_path(path.to_string_lossy().as_ref());
        if !matches!(language, Language::Rust | Language::Cpp) {
            continue;
        }
        let rel = path
            .strip_prefix(repo_root)
            .with_context(|| {
                format!(
                    "path {} outside root {}",
                    path.display(),
                    repo_root.display()
                )
            })?
            .to_path_buf();
        out.push(rel);
    }
    Ok(())
}

/// Count physical lines in raw source (`wc -l` semantics).
///
/// Counts newline bytes; a final non-newline-terminated line still counts as
/// one line so editor-visible content is preserved.
pub fn count_raw_lines(source: &str) -> usize {
    if source.is_empty() {
        return 0;
    }
    let newlines = bytecount_newlines(source);
    if source.ends_with('\n') {
        newlines
    } else {
        newlines + 1
    }
}

fn bytecount_newlines(source: &str) -> usize {
    source.bytes().filter(|&b| b == b'\n').count()
}

/// Count function definitions in raw source via language-aware regexes.
///
/// These are independent of the Tree-sitter walk used for `ast_function_count`
/// so the parity check is a real cross-check, not a tautology. String and
/// comment bodies are blanked first so fixture literals containing `fn …`
/// do not inflate the raw count.
pub fn count_raw_functions(source: &str, language: Language) -> usize {
    let scrubbed = scrub_strings_and_comments(source, language);
    match language {
        Language::Rust => rust_fn_regex().find_iter(&scrubbed).count(),
        Language::Cpp => cpp_fn_regex().find_iter(&scrubbed).count(),
        _ => 0,
    }
}

/// Replace string / comment payloads with spaces (length-preserving) so raw
/// function regexes only see real declarations.
fn scrub_strings_and_comments(source: &str, language: Language) -> String {
    let bytes = source.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        // Line comment
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            out.push(b'/');
            out.push(b'/');
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                out.push(b' ');
                i += 1;
            }
            continue;
        }
        // Block comment
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            out.push(b'/');
            out.push(b'*');
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                out.push(if bytes[i] == b'\n' { b'\n' } else { b' ' });
                i += 1;
            }
            if i + 1 < bytes.len() {
                out.push(b'*');
                out.push(b'/');
                i += 2;
            }
            continue;
        }
        // Rust raw string r#"…"#" / r"…"
        if matches!(language, Language::Rust) && bytes[i] == b'r' {
            let mut j = i + 1;
            let mut hashes = 0usize;
            while j < bytes.len() && bytes[j] == b'#' {
                hashes += 1;
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'"' {
                out.extend(std::iter::repeat_n(b' ', j + 1 - i));
                i = j + 1;
                let closing = format!("\"{}", "#".repeat(hashes));
                let closing_bytes = closing.as_bytes();
                while i + closing_bytes.len() <= bytes.len()
                    && &bytes[i..i + closing_bytes.len()] != closing_bytes
                {
                    out.push(if bytes[i] == b'\n' { b'\n' } else { b' ' });
                    i += 1;
                }
                let close_len = closing_bytes.len().min(bytes.len().saturating_sub(i));
                out.extend(std::iter::repeat_n(b' ', close_len));
                i += close_len;
                continue;
            }
        }
        // Ordinary / byte string
        if bytes[i] == b'"' || (bytes[i] == b'b' && i + 1 < bytes.len() && bytes[i + 1] == b'"') {
            if bytes[i] == b'b' {
                out.push(b' ');
                i += 1;
            }
            out.push(b' ');
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    out.push(b' ');
                    out.push(b' ');
                    i += 2;
                    continue;
                }
                if bytes[i] == b'"' {
                    out.push(b' ');
                    i += 1;
                    break;
                }
                out.push(if bytes[i] == b'\n' { b'\n' } else { b' ' });
                i += 1;
            }
            continue;
        }
        // Char literal
        if bytes[i] == b'\'' {
            out.push(b' ');
            i += 1;
            if i < bytes.len() && bytes[i] == b'\\' && i + 1 < bytes.len() {
                out.push(b' ');
                out.push(b' ');
                i += 2;
            } else if i < bytes.len() {
                out.push(b' ');
                i += 1;
            }
            if i < bytes.len() && bytes[i] == b'\'' {
                out.push(b' ');
                i += 1;
            }
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| source.to_string())
}

fn rust_fn_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"(?m)^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:unsafe\s+)?(?:const\s+)?(?:extern\s+"[^"]+"\s+)?fn\s+[A-Za-z_][A-Za-z0-9_]*"#,
        )
        .expect("rust fn regex")
    })
}

fn cpp_fn_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // Approximation for C/C++ definitions: return-type name(… ) {  — skips
    // most control-flow keywords. Intentionally conservative; the AST walk is
    // authoritative when they disagree within the allowed parity slack.
    RE.get_or_init(|| {
        Regex::new(
            r#"(?m)^[ \t]*(?:(?:inline|static|extern|virtual|constexpr|noexcept|explicit|friend|typename|template\s*<[^;{]*>)\s+)*(?:[A-Za-z_][\w:<>,\s\*&]*\s+)+([A-Za-z_][\w]*)\s*\([^;{]*\)\s*(?:const\s*)?(?:override\s*)?(?:final\s*)?(?:noexcept(?:\s*\([^)]*\))?\s*)?\{"#,
        )
        .expect("cpp fn regex")
    })
}

/// Open (or create) a cache at `cache_path` and run Stage 1 host parse.
pub fn host_parse_repo(
    root: &Path,
    cache_path: &Path,
    options: &HostParseOptions,
) -> Result<HostParseReport> {
    if let Some(parent) = cache_path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("creating cache directory {}", parent.display()))?;
    }
    let mut cache = AstCache::open(
        cache_path
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("cache path is not UTF-8"))?,
    )?;
    host_parse(root, &mut cache, options)
}

/// Ingest the host repository into `cache` and return a parity report.
pub fn host_parse(
    root: &Path,
    cache: &mut AstCache,
    options: &HostParseOptions,
) -> Result<HostParseReport> {
    let sources = discover_host_sources(root, options)?;
    let files_discovered = sources.len();
    if files_discovered == 0 {
        bail!(
            "no Rust/C++ host sources discovered under {}",
            root.display()
        );
    }

    let pool = match options.threads {
        Some(n) => ParserWorkerPool::new(WorkerPoolConfig::with_threads(n))?,
        None => ParserWorkerPool::with_default_config()?,
    };

    // Disable CACHE-203 masking for Stage 1 inception: H_node must match the
    // physical on-disk structure. Masking remains the default for outbound /
    // LLM paths via ParseJob::file.
    let jobs: Vec<ParseJob> = sources
        .iter()
        .map(|rel| {
            let abs = root.join(rel);
            ParseJob::file_with_policy(abs.to_string_lossy().into_owned(), MaskPolicy::disabled())
        })
        .collect();

    info!(
        files = jobs.len(),
        threads = pool.config().threads,
        "BOOTSTRAP-701 host-parse batch"
    );
    let parsed_batch = pool.parse_batch_blocking(jobs);

    let mut files = Vec::new();
    let mut mapped = Vec::new();
    let mut files_parsed = 0usize;
    let mut files_failed = 0usize;
    let mut error_nodes = 0usize;
    let mut total_raw_lines = 0usize;
    let mut total_ast_lines = 0usize;
    let mut total_raw_functions = 0usize;
    let mut total_ast_functions = 0usize;
    let mut total_ast_nodes = 0usize;
    let mut hashes_faithful = true;
    let mut failure_notes = Vec::new();

    for (rel, result) in sources.iter().zip(parsed_batch) {
        let rel_display = rel.to_string_lossy().into_owned();
        let abs = root.join(rel);
        let source = match fs::read_to_string(&abs) {
            Ok(s) => s,
            Err(err) => {
                files_failed += 1;
                failure_notes.push(format!("{rel_display}: read failed: {err}"));
                continue;
            }
        };
        let language = Language::from_path(&rel_display);

        let parsed = match result {
            Ok(p) => p,
            Err(err) => {
                files_failed += 1;
                failure_notes.push(format!("{rel_display}: parse failed: {err:#}"));
                continue;
            }
        };

        // Normalize cache / report paths to repo-relative form so H_node
        // lookups stay stable regardless of absolute cwd.
        let mut parsed = parsed;
        parsed.path = rel_display.clone();

        let error_free = !contains_error_or_missing(&parsed.root);
        if !error_free {
            error_nodes += count_error_or_missing(&parsed.root);
            failure_notes.push(format!("{rel_display}: ERROR/MISSING nodes present in AST"));
        }

        let raw_line_count = count_raw_lines(&source);
        let ast_line_count = ast_covered_lines(&parsed.root, &source);
        let raw_function_count = count_raw_functions(&source, language);
        let ast_functions = collect_function_nodes(&parsed.root, language, &source);
        let ast_function_count = ast_functions.len();

        let root_covers_source =
            parsed.root.start_byte == 0 && parsed.root.end_byte == source.len();

        if options.cache_write {
            cache
                .upsert_parse(&parsed)
                .with_context(|| format!("upsert_parse {rel_display}"))?;
        }

        // Map functions → H_node.
        let mut file_functions_mapped = 0usize;
        for (node, name) in &ast_functions {
            if node.hash.as_str().is_empty() {
                hashes_faithful = false;
                continue;
            }
            if options.cache_write {
                let row = cache.node_by_hash(&parsed.path, &node.hash)?;
                if row.is_none() {
                    hashes_faithful = false;
                    failure_notes.push(format!(
                        "{rel_display}: function `{name}` H_node missing from cache"
                    ));
                    continue;
                }
            }
            mapped.push(MappedEntity {
                path: parsed.path.clone(),
                name: name.clone(),
                kind: MappedEntityKind::Function,
                node_id: node.id,
                node_hash: node.hash.clone(),
                ast_kind: node.kind.clone(),
            });
            file_functions_mapped += 1;
        }

        // Map memory-pointer / allocation sites → H_node via STREAM markers.
        let mut file_memory_mapped = 0usize;
        for entity in discover_memory_pointer_entities(&parsed, &source) {
            if options.cache_write {
                let row = cache.node_by_hash(&parsed.path, &entity.node_hash)?;
                if row.is_none() {
                    hashes_faithful = false;
                    failure_notes.push(format!(
                        "{rel_display}: memory pointer `{}` H_node missing from cache",
                        entity.name
                    ));
                    continue;
                }
            }
            mapped.push(entity.clone());
            file_memory_mapped += 1;
        }

        // Line parity: root span covers the file and line counts match within
        // a single trailing-newline tolerance. Function parity: AST function
        // count is the structural truth; raw regex must not under-count by
        // more than the language-specific slack (macros / templates).
        let line_parity = root_covers_source
            && (raw_line_count == ast_line_count || raw_line_count.abs_diff(ast_line_count) <= 1);
        let function_parity =
            function_counts_parity(raw_function_count, ast_function_count, language);
        // AST node count must at least account for every function node plus
        // the translation-unit root — a structural lower bound tying the DoD
        // "AST node count" check to the raw function/line metrics.
        let node_parity = parsed.node_count >= ast_function_count.saturating_add(1)
            && parsed.node_count > 0
            && (ast_function_count == 0
                || parsed.node_count >= raw_line_count.min(ast_function_count));
        let parity_ok = line_parity && function_parity && node_parity && error_free;

        files.push(FileParity {
            path: parsed.path.clone(),
            language: language.as_str().to_string(),
            raw_line_count,
            ast_line_count,
            raw_function_count,
            ast_function_count,
            ast_node_count: parsed.node_count,
            error_free,
            root_covers_source,
            functions_mapped: file_functions_mapped,
            memory_pointers_mapped: file_memory_mapped,
            parity_ok,
        });

        files_parsed += 1;
        total_raw_lines += raw_line_count;
        total_ast_lines += ast_line_count;
        total_raw_functions += raw_function_count;
        total_ast_functions += ast_function_count;
        total_ast_nodes += parsed.node_count;
    }

    let functions_mapped = mapped
        .iter()
        .filter(|m| m.kind == MappedEntityKind::Function)
        .count();
    let memory_pointers_mapped = mapped
        .iter()
        .filter(|m| m.kind == MappedEntityKind::MemoryPointer)
        .count();

    let error_free = error_nodes == 0 && files_failed == 0;
    let parity_ok = !files.is_empty() && files.iter().all(|f| f.parity_ok);
    let mut ok = error_free && hashes_faithful && files_parsed == files_discovered;
    if options.require_error_free {
        ok &= error_free;
    }
    if options.require_parity {
        ok &= parity_ok;
    }
    // Every discovered function must map to an H_node.
    ok &= functions_mapped == total_ast_functions;

    let detail = if ok {
        format!(
            "host-parse ok: {files_parsed}/{files_discovered} files, \
             {total_ast_nodes} AST nodes, {functions_mapped} functions, \
             {memory_pointers_mapped} memory pointers, parity=ok"
        )
    } else {
        let notes = if failure_notes.is_empty() {
            "parity or mapping failure".to_string()
        } else {
            failure_notes.join("; ")
        };
        format!(
            "host-parse incomplete: parsed={files_parsed}/{files_discovered} \
             failed={files_failed} error_nodes={error_nodes} \
             parity_ok={parity_ok} hashes_faithful={hashes_faithful}: {notes}"
        )
    };

    if !ok {
        warn!(%detail, "BOOTSTRAP-701 host-parse did not meet DoD");
    } else {
        info!(%detail, "BOOTSTRAP-701 host-parse DoD satisfied");
    }

    Ok(HostParseReport {
        root: root.display().to_string(),
        files_discovered,
        files_parsed,
        files_failed,
        error_nodes,
        total_raw_lines,
        total_ast_lines,
        total_raw_functions,
        total_ast_functions,
        total_ast_nodes,
        functions_mapped,
        memory_pointers_mapped,
        parity_ok,
        error_free,
        hashes_faithful,
        ok,
        detail,
        files,
        mapped,
    })
}

/// Assert BOOTSTRAP-701 parity DoD against an existing report.
pub fn assert_host_parity(report: &HostParseReport) -> Result<()> {
    if !report.error_free {
        bail!(
            "ERROR/MISSING nodes present (count={}): {}",
            report.error_nodes,
            report.detail
        );
    }
    if report.total_raw_lines == 0 || report.total_ast_lines == 0 {
        bail!("line counts must be non-zero after host parse");
    }
    if report.total_raw_lines.abs_diff(report.total_ast_lines) > report.files_parsed {
        bail!(
            "line-count parity failed: raw={} ast={}",
            report.total_raw_lines,
            report.total_ast_lines
        );
    }
    if report.total_ast_functions == 0 {
        bail!("expected at least one function AST node in the host codebase");
    }
    if report.functions_mapped != report.total_ast_functions {
        bail!(
            "function→H_node mapping incomplete: mapped={} ast_functions={}",
            report.functions_mapped,
            report.total_ast_functions
        );
    }
    if report.total_ast_nodes
        < report
            .total_ast_functions
            .saturating_add(report.files_parsed)
    {
        bail!(
            "AST node count {} too small for {} functions across {} files",
            report.total_ast_nodes,
            report.total_ast_functions,
            report.files_parsed
        );
    }
    if !report.parity_ok || !report.ok {
        bail!("host-parse parity failed: {}", report.detail);
    }
    Ok(())
}

fn function_counts_parity(raw: usize, ast: usize, language: Language) -> bool {
    if raw == ast {
        return true;
    }
    // C++ regex under-counts templates / macros; allow AST to be the
    // strict superset within a bounded slack. Rust regex tracks `fn` items
    // closely — allow a small slack for `fn` inside macro_rules expansions
    // that Tree-sitter still surfaces as function_item.
    let slack = match language {
        Language::Rust => 2usize.max(ast / 50),
        Language::Cpp => 8usize.max(ast / 5),
        _ => 0,
    };
    ast >= raw.saturating_sub(slack) && raw + slack >= ast.saturating_sub(slack)
}

fn ast_covered_lines(root: &AstNode, source: &str) -> usize {
    let end = root.end_byte.min(source.len());
    let start = root.start_byte.min(end);
    count_raw_lines(&source[start..end])
}

fn count_error_or_missing(node: &AstNode) -> usize {
    let mut n = if node.kind == "ERROR" || node.kind == "MISSING" {
        1
    } else {
        0
    };
    for child in &node.children {
        n += count_error_or_missing(child);
    }
    n
}

fn is_function_kind(kind: &str, language: Language) -> bool {
    match language {
        // `function_signature_item` covers trait method signatures; without
        // it, raw `fn` regex counts diverge from the AST on trait-heavy files.
        Language::Rust => kind == "function_item" || kind == "function_signature_item",
        Language::Cpp => kind == "function_definition",
        Language::Python | Language::Javascript => kind == "function_definition",
        Language::Go => kind == "function_declaration" || kind == "method_declaration",
        Language::Java => kind == "method_declaration",
        Language::Kotlin => kind == "function_declaration",
        _ => false,
    }
}

fn collect_function_nodes<'a>(
    node: &'a AstNode,
    language: Language,
    source: &str,
) -> Vec<(&'a AstNode, String)> {
    let mut out = Vec::new();
    collect_function_nodes_into(node, language, source, &mut out);
    out
}

fn collect_function_nodes_into<'a>(
    node: &'a AstNode,
    language: Language,
    source: &str,
    out: &mut Vec<(&'a AstNode, String)>,
) {
    if is_function_kind(&node.kind, language) {
        let name = function_name_from_source(node, language, source)
            .unwrap_or_else(|| format!("anon_{}", node.id));
        out.push((node, name));
    }
    for child in &node.children {
        collect_function_nodes_into(child, language, source, out);
    }
}

fn function_name_from_source(node: &AstNode, language: Language, source: &str) -> Option<String> {
    let ident = match language {
        Language::Cpp => find_kind(node, "function_declarator")
            .and_then(|decl| {
                decl.children
                    .iter()
                    .find(|c| c.kind == "identifier" || c.kind == "field_identifier")
            })
            .or_else(|| first_identifier(node)),
        _ => node
            .children
            .iter()
            .find(|c| c.kind == "identifier")
            .or_else(|| first_identifier(node)),
    }?;
    source
        .get(ident.start_byte..ident.end_byte)
        .map(|s| s.to_string())
}

fn first_identifier(node: &AstNode) -> Option<&AstNode> {
    if node.kind == "identifier"
        || node.kind == "field_identifier"
        || node.kind == "type_identifier"
    {
        return Some(node);
    }
    for child in &node.children {
        if let Some(found) = first_identifier(child) {
            return Some(found);
        }
    }
    None
}

fn find_kind<'a>(node: &'a AstNode, kind: &str) -> Option<&'a AstNode> {
    if node.kind == kind {
        return Some(node);
    }
    for child in &node.children {
        if let Some(found) = find_kind(child, kind) {
            return Some(found);
        }
    }
    None
}

fn discover_memory_pointer_entities(parsed: &ParseResult, source: &str) -> Vec<MappedEntity> {
    let stream = serialize_parse(parsed, Some(source), StreamOptions::default());
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for symbol in &stream.symbols {
        let name = symbol.name.as_deref().unwrap_or("");
        if name.is_empty() {
            continue;
        }
        let is_memory = is_memory_allocation_name(name)
            || is_rust_memory_pointer_name(name)
            || name.contains("MemoryPointer")
            || name.contains("SharedMemory");
        if !is_memory {
            continue;
        }
        if !matches!(symbol.op, IntentOp::Func | IntentOp::Call | IntentOp::Decl) {
            continue;
        }
        let Some(hash) = symbol.hash.clone() else {
            continue;
        };
        let key = (symbol.node_id, hash.0.clone());
        if !seen.insert(key) {
            continue;
        }
        out.push(MappedEntity {
            path: parsed.path.clone(),
            name: name.to_string(),
            kind: MappedEntityKind::MemoryPointer,
            node_id: symbol.node_id,
            node_hash: hash,
            ast_kind: symbol.kind.clone(),
        });
    }
    out
}

fn is_rust_memory_pointer_name(name: &str) -> bool {
    let base = name.rsplit("::").next().unwrap_or(name);
    matches!(
        base,
        "Box"
            | "Vec"
            | "with_capacity"
            | "from_raw"
            | "into_raw"
            | "as_mut_ptr"
            | "as_ptr"
            | "alloc"
            | "dealloc"
            | "allocate"
            | "deallocate"
            | "NonNull"
            | "Unique"
            | "malloc"
            | "calloc"
            | "realloc"
            | "free"
            | "mmap"
            | "munmap"
    ) || base.starts_with("alloc_")
        || base.ends_with("_alloc")
        || name.contains("AllocateSharedMemory")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_line_count_matches_newline_terminated_file() {
        assert_eq!(count_raw_lines(""), 0);
        assert_eq!(count_raw_lines("a"), 1);
        assert_eq!(count_raw_lines("a\n"), 1);
        assert_eq!(count_raw_lines("a\nb\n"), 2);
        assert_eq!(count_raw_lines("a\nb"), 2);
    }

    #[test]
    fn rust_raw_function_regex_counts_items() {
        let src = r#"
pub fn alpha() {}
async fn beta() {}
pub(crate) unsafe fn gamma() {}
fn delta<T>(x: T) -> T { x }
"#;
        assert_eq!(count_raw_functions(src, Language::Rust), 4);
    }
}
