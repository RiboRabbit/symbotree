//! AGENT-3705 — Greenfield FileRoot / CrateRoot Inject.
//!
//! Reduction (ADR D5): \(\mathrm{New}\equiv\mathrm{Inject}(H_{\mathrm{file}})\).
//! Synthetic structural anchors \(H_{\mathrm{file}}\) / \(H_{\mathrm{crate}}\) are
//! Inject/Replace targets for empty-module / new-file creation. Authority stays
//! structural surgery — never freeform whole-file dumps as Mut/New authority.
//!
//! Complexity: emit \(O(1)\) fixed templates; path checks \(O(|\mathrm{components}|)\);
//! no full-repo scan.

use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};
use symbotree_core::hash::structural_hash;
use symbotree_core::{Language, NodeHash, SurgeryIntent, SurgeryOp};
use thiserror::Error;

/// Ticket id stamped on greenfield honesty envelopes.
pub const GREENFIELD_TICKET: &str = "AGENT-3705";

/// Replacement kind for empty-module body materialization.
pub const EMPTY_MODULE_KIND: &str = "empty_module";

/// Named symbol always present in an empty greenfield module (query→edit).
pub const GREENFIELD_ANCHOR_NAME: &str = "greenfield_anchor";

/// Synthetic FileRoot structural kind (CACHE-202 domain).
pub const FILE_ROOT_KIND: &str = "FileRoot";

/// Synthetic CrateRoot structural kind.
pub const CRATE_ROOT_KIND: &str = "CrateRoot";

/// Compile-once cached digests (process-lifetime `OnceLock`).
mod anchors {
    use super::*;
    use std::sync::OnceLock;
    pub static H_FILE: OnceLock<NodeHash> = OnceLock::new();
    pub static H_CRATE: OnceLock<NodeHash> = OnceLock::new();
}

/// \(H_{\mathrm{file}}\) — synthetic FileRoot structural hash (empty children).
pub fn h_file() -> NodeHash {
    anchors::H_FILE
        .get_or_init(|| structural_hash(FILE_ROOT_KIND, &[]))
        .clone()
}

/// \(H_{\mathrm{crate}}\) — synthetic CrateRoot structural hash (empty children).
pub fn h_crate() -> NodeHash {
    anchors::H_CRATE
        .get_or_init(|| structural_hash(CRATE_ROOT_KIND, &[]))
        .clone()
}

/// Cached \(H_{\mathrm{file}}\) hex for intent JSON / equality.
pub fn h_file_hex() -> &'static str {
    anchors::H_FILE
        .get_or_init(|| structural_hash(FILE_ROOT_KIND, &[]))
        .as_str()
}

/// Cached \(H_{\mathrm{crate}}\) hex.
pub fn h_crate_hex() -> &'static str {
    anchors::H_CRATE
        .get_or_init(|| structural_hash(CRATE_ROOT_KIND, &[]))
        .as_str()
}

pub fn is_file_root_hash(hash: &NodeHash) -> bool {
    hash.as_str() == h_file_hex()
}

pub fn is_crate_root_hash(hash: &NodeHash) -> bool {
    hash.as_str() == h_crate_hex()
}

pub fn is_greenfield_anchor_hash(hash: &NodeHash) -> bool {
    is_file_root_hash(hash) || is_crate_root_hash(hash)
}

#[derive(Debug, Error)]
pub enum GreenfieldError {
    #[error("path escape: {0}")]
    PathEscape(String),
    #[error("unsupported greenfield language `{0}`")]
    UnsupportedLanguage(String),
    #[error("greenfield intent missing FileRoot/CrateRoot target")]
    MissingAnchor,
    #[error("overwrite existing path without lease: {0}")]
    OverwriteWithoutLease(String),
    #[error("empty path")]
    EmptyPath,
}

/// Result of materializing an empty module against \(H_{\mathrm{file}}\) /
/// \(H_{\mathrm{crate}}\) (in-memory only; caller persists).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GreenfieldReport {
    pub ticket: String,
    pub path: String,
    pub language: String,
    pub anchor: String,
    pub target_hash: String,
    pub replacement_kind: String,
    pub source: String,
    pub anchor_name: String,
    pub created: bool,
    pub llm_syntax_bypassed: bool,
    pub claim_bound: String,
}

/// Build the canonical Inject intent against \(H_{\mathrm{file}}\) or \(H_{\mathrm{crate}}\).
pub fn greenfield_inject_intent(crate_root: bool) -> SurgeryIntent {
    let (hash, label) = if crate_root {
        (h_crate(), CRATE_ROOT_KIND)
    } else {
        (h_file(), FILE_ROOT_KIND)
    };
    SurgeryIntent {
        target_hash: hash,
        operation: SurgeryOp::Inject {
            replacement_kind: EMPTY_MODULE_KIND.into(),
        },
        rationale: format!("AGENT-3705 New≡Inject({label}) empty module"),
    }
}

/// True when intents / MCP shorthand select the greenfield New rail.
pub fn is_greenfield_request(
    target_name: &str,
    replacement_kind: &str,
    intents: &[SurgeryIntent],
) -> bool {
    if target_name == FILE_ROOT_KIND || target_name == CRATE_ROOT_KIND {
        return true;
    }
    if replacement_kind == EMPTY_MODULE_KIND {
        return true;
    }
    intents.iter().any(|i| {
        is_greenfield_anchor_hash(&i.target_hash)
            && matches!(
                i.operation,
                SurgeryOp::Inject { .. } | SurgeryOp::Replace { .. }
            )
    })
}

/// Emit empty-module source with a named [`GREENFIELD_ANCHOR_NAME`] symbol.
///
/// Bound: \(O(1)\) fixed templates for core languages.
pub fn emit_empty_module(language: Language) -> Result<String, GreenfieldError> {
    let name = GREENFIELD_ANCHOR_NAME;
    let src = match language {
        Language::Rust => format!(
            "//! AGENT-3705 greenfield empty module (FileRoot Inject).\n\
             pub fn {name}() {{}}\n"
        ),
        Language::Python => format!(
            "\"\"\"AGENT-3705 greenfield empty module (FileRoot Inject).\"\"\"\n\
             \n\
             def {name}():\n\
                 pass\n"
        ),
        Language::Javascript | Language::Typescript | Language::Tsx => format!(
            "// AGENT-3705 greenfield empty module (FileRoot Inject).\n\
             export function {name}() {{}}\n"
        ),
        Language::Cpp => format!(
            "/* AGENT-3705 greenfield empty module (FileRoot Inject). */\n\
             void {name}(void) {{}}\n"
        ),
        Language::Java => format!(
            "/* AGENT-3705 greenfield empty module (FileRoot Inject). */\n\
             public class GreenfieldModule {{\n\
                 public static void {name}() {{}}\n\
             }}\n"
        ),
        Language::Go => format!(
            "// AGENT-3705 greenfield empty module (FileRoot Inject).\n\
             package greenfield\n\
             \n\
             func {name}() {{}}\n"
        ),
        Language::Kotlin => format!(
            "// AGENT-3705 greenfield empty module (FileRoot Inject).\n\
             fun {name}() {{}}\n"
        ),
        other => return Err(GreenfieldError::UnsupportedLanguage(other.as_str().into())),
    };
    Ok(src)
}

/// Resolve `path` under `root`, refusing traversal / leave-repo escapes.
///
/// - Relative paths must stay under `root` (no `..` past root).
/// - Absolute paths are admitted when they normalize without `..` escape
///   from their own absolute prefix (sandbox fixtures under `/tmp/...`).
///   Absolute paths that *do* strip-prefix under `root` are also admitted.
///
/// Complexity: \(O(|\mathrm{components}|)\).
pub fn resolve_under_root(root: &Path, path: &str) -> Result<PathBuf, GreenfieldError> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(GreenfieldError::EmptyPath);
    }
    let raw = Path::new(trimmed);

    // Fast refuse: any `..` that pops past the start of a relative walk.
    if !raw.is_absolute() {
        let mut depth = 0i32;
        for comp in raw.components() {
            match comp {
                Component::CurDir => {}
                Component::ParentDir => {
                    depth -= 1;
                    if depth < 0 {
                        return Err(GreenfieldError::PathEscape(
                            "path escapes root via ..".into(),
                        ));
                    }
                }
                Component::Normal(_) => depth += 1,
                Component::RootDir | Component::Prefix(_) => {
                    return Err(GreenfieldError::PathEscape(
                        "unexpected path component".into(),
                    ));
                }
            }
        }
        return Ok(root.join(raw));
    }

    // Absolute: normalize components; refuse if `..` pops above the absolute root.
    let mut normalized = PathBuf::new();
    for comp in raw.components() {
        match comp {
            Component::RootDir | Component::Prefix(_) => {
                normalized.push(comp.as_os_str());
            }
            Component::CurDir => {}
            Component::ParentDir => {
                // Pop only Normal components; never remove RootDir.
                if normalized
                    .components()
                    .next_back()
                    .is_some_and(|c| matches!(c, Component::Normal(_)))
                {
                    normalized.pop();
                } else {
                    return Err(GreenfieldError::PathEscape(
                        "absolute path escapes via ..".into(),
                    ));
                }
            }
            Component::Normal(s) => normalized.push(s),
        }
    }
    Ok(normalized)
}

/// Materialize empty-module source for a greenfield Inject (no FS write).
pub fn materialize_greenfield(
    path: &str,
    crate_root: bool,
) -> Result<GreenfieldReport, GreenfieldError> {
    let language = Language::from_path(path);
    if matches!(language, Language::Unknown) {
        return Err(GreenfieldError::UnsupportedLanguage("unknown".into()));
    }
    let source = emit_empty_module(language)?;
    let (hash, anchor) = if crate_root {
        (h_crate_hex(), CRATE_ROOT_KIND)
    } else {
        (h_file_hex(), FILE_ROOT_KIND)
    };
    Ok(GreenfieldReport {
        ticket: GREENFIELD_TICKET.into(),
        path: path.to_string(),
        language: language.as_str().into(),
        anchor: anchor.into(),
        target_hash: hash.into(),
        replacement_kind: EMPTY_MODULE_KIND.into(),
        source,
        anchor_name: GREENFIELD_ANCHOR_NAME.into(),
        created: true,
        llm_syntax_bypassed: true,
        claim_bound: "New_equiv_Inject_H_file_not_freeform_dump".into(),
    })
}

/// Prefer crate-root when any intent / name selects CrateRoot.
pub fn wants_crate_root(target_name: &str, intents: &[SurgeryIntent]) -> bool {
    target_name == CRATE_ROOT_KIND || intents.iter().any(|i| is_crate_root_hash(&i.target_hash))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn h_file_and_h_crate_are_stable_and_distinct() {
        let a = h_file_hex().to_string();
        let b = h_file_hex().to_string();
        assert_eq!(a, b);
        assert_eq!(a.len(), 64);
        assert_ne!(h_file_hex(), h_crate_hex());
        assert!(is_file_root_hash(&h_file()));
        assert!(is_crate_root_hash(&h_crate()));
        assert!(!is_file_root_hash(&h_crate()));
    }

    #[test]
    fn empty_module_emits_named_anchor_for_core_langs() {
        for lang in [
            Language::Rust,
            Language::Python,
            Language::Javascript,
            Language::Cpp,
            Language::Java,
            Language::Go,
        ] {
            let src = emit_empty_module(lang).unwrap();
            assert!(
                src.contains(GREENFIELD_ANCHOR_NAME),
                "{lang:?} missing anchor"
            );
            assert!(!src.is_empty());
        }
    }

    #[test]
    fn path_escape_refuses_parent_traversal() {
        let dir = tempdir().unwrap();
        let err = resolve_under_root(dir.path(), "../outside.rs").unwrap_err();
        assert!(matches!(err, GreenfieldError::PathEscape(_)), "{err}");
    }

    #[test]
    fn path_under_root_admits_new_leaf() {
        let dir = tempdir().unwrap();
        let p = resolve_under_root(dir.path(), "sandbox/new_mod.rs").unwrap();
        assert!(p.ends_with("sandbox/new_mod.rs") || p.to_string_lossy().contains("sandbox"));
    }

    #[test]
    fn absolute_sandbox_path_without_dotdot_admits() {
        let dir = tempdir().unwrap();
        let leaf = dir.path().join("gf.rs");
        let resolved = resolve_under_root(Path::new("/workspace"), leaf.to_str().unwrap()).unwrap();
        assert_eq!(resolved, leaf);
    }

    #[test]
    fn materialize_rust_file_root() {
        let r = materialize_greenfield("sandbox/gf.rs", false).unwrap();
        assert_eq!(r.anchor, FILE_ROOT_KIND);
        assert_eq!(r.target_hash, h_file_hex());
        assert!(r.source.contains("greenfield_anchor"));
        assert!(r.llm_syntax_bypassed);
    }

    #[test]
    fn greenfield_intent_targets_h_file() {
        let i = greenfield_inject_intent(false);
        assert!(is_file_root_hash(&i.target_hash));
        assert!(matches!(
            i.operation,
            SurgeryOp::Inject {
                replacement_kind
            } if replacement_kind == EMPTY_MODULE_KIND
        ));
    }

    #[test]
    fn is_greenfield_request_detects_shorthand() {
        assert!(is_greenfield_request(
            "FileRoot",
            "parameterized_query",
            &[]
        ));
        assert!(is_greenfield_request("x", EMPTY_MODULE_KIND, &[]));
        assert!(is_greenfield_request(
            "x",
            "y",
            &[greenfield_inject_intent(false)]
        ));
        assert!(!is_greenfield_request(
            "RawSQLExecution",
            "parameterized_query",
            &[]
        ));
    }
}
