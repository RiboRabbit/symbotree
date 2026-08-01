//! Strict fidelity & formatting preservation (DECODER-502).
//!
//! Surgical patches operate strictly on AST byte spans and completely
//! insulate the surrounding raw text layout: indentation, spacing, and
//! comments outside the excised/injected node must remain byte-identical.
//!
//! This module:
//! 1. Maps byte-range + line/column offsets of surgery targets.
//! 2. Interpolates codegen fragments seamlessly into the original buffer
//!    (indent-aware injection; no sibling reformatting).
//! 3. Asserts outside-span identity and unified-diff locality.

use serde::{Deserialize, Serialize};
use symbotree_core::AstNode;
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum FidelityError {
    #[error(
        "outside-span formatting mutated: prefix mismatch before byte {start_byte} \
         (surrounding indentation/comments must stay identical)"
    )]
    PrefixMutated { start_byte: usize },
    #[error(
        "outside-span formatting mutated: suffix mismatch after byte {end_byte} \
         (surrounding indentation/comments must stay identical)"
    )]
    SuffixMutated { end_byte: usize },
    #[error(
        "unified diff touches non-target lines (old rows {touched_start}-{touched_end}); \
         structural command only covers rows {span_start}-{span_end}"
    )]
    DiffEscapedTarget {
        touched_start: usize,
        touched_end: usize,
        span_start: usize,
        span_end: usize,
    },
    #[error("byte span [{start_byte}, {end_byte}) is out of range for source of len {source_len}")]
    SpanOutOfRange {
        start_byte: usize,
        end_byte: usize,
        source_len: usize,
    },
}

/// Byte-range plus line/column map for an excised / replaced / inject-anchor node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceSpan {
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_row: usize,
    pub start_column: usize,
    pub end_row: usize,
    pub end_column: usize,
}

impl SourceSpan {
    pub fn from_node(node: &AstNode) -> Self {
        Self {
            start_byte: node.start_byte,
            end_byte: node.end_byte,
            start_row: node.start_row,
            start_column: node.start_column,
            end_row: node.end_row,
            end_column: node.end_column,
        }
    }

    /// Map offsets from a raw `[start, end)` byte range against `source`.
    pub fn from_bytes(
        source: &str,
        start_byte: usize,
        end_byte: usize,
    ) -> Result<Self, FidelityError> {
        if end_byte < start_byte || end_byte > source.len() {
            return Err(FidelityError::SpanOutOfRange {
                start_byte,
                end_byte,
                source_len: source.len(),
            });
        }
        let (start_row, start_column) = byte_to_point(source, start_byte);
        let (end_row, end_column) = byte_to_point(source, end_byte);
        Ok(Self {
            start_byte,
            end_byte,
            start_row,
            start_column,
            end_row,
            end_column,
        })
    }

    pub fn len(&self) -> usize {
        self.end_byte.saturating_sub(self.start_byte)
    }

    pub fn is_empty(&self) -> bool {
        self.start_byte >= self.end_byte
    }
}

/// Per-edit fidelity record emitted with every surgical splice.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpanFidelity {
    pub span: SourceSpan,
    /// Bytes of the replacement / injection fragment written into the buffer.
    pub replacement_len: usize,
    /// True when prefix+suffix outside the target span stayed byte-identical.
    pub outside_identical: bool,
}

/// Aggregate fidelity verdict for a surgery workspace apply.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FidelityReport {
    /// Every edit preserved surrounding raw text layout.
    pub outside_identical: bool,
    /// Unified diff hunks only touch lines covered by structural commands.
    pub diff_local_to_targets: bool,
    pub spans: Vec<SpanFidelity>,
    /// Unified diff of original → modified (empty when byte-identical).
    pub unified_diff: String,
}

/// Convert a byte offset into (row, column) using UTF-8 byte indexing that
/// matches Tree-sitter's point convention (0-based rows/columns, columns count
/// UTF-8 bytes within the line — same as `tree_sitter::Point`).
pub fn byte_to_point(source: &str, byte: usize) -> (usize, usize) {
    let byte = byte.min(source.len());
    let mut row = 0usize;
    let mut line_start = 0usize;
    for (idx, b) in source.as_bytes().iter().enumerate() {
        if idx >= byte {
            break;
        }
        if *b == b'\n' {
            row += 1;
            line_start = idx + 1;
        }
    }
    (row, byte.saturating_sub(line_start))
}

/// Leading whitespace (tabs/spaces) of the line that contains `byte`.
///
/// Used to interpolate injected fragments at the same visual column as the
/// surrounding layout — without reformatting sibling lines.
pub fn leading_indent_at(source: &str, byte: usize) -> String {
    let byte = byte.min(source.len());
    let line_start = source.as_bytes()[..byte]
        .iter()
        .rposition(|b| *b == b'\n')
        .map(|i| i + 1)
        .unwrap_or(0);
    source.as_bytes()[line_start..byte]
        .iter()
        .take_while(|b| **b == b' ' || **b == b'\t')
        .map(|b| *b as char)
        .collect()
}

/// Seamlessly interpolate a codegen fragment into the original layout.
///
/// - Preserves the caller's decision about a leading newline.
/// - Re-indents non-empty lines to `indent` so Injected nodes sit at the
///   same column as the anchor (top-level → empty indent).
/// - Does **not** touch any bytes outside the eventual splice range.
pub fn interpolate_fragment(fragment: &str, indent: &str) -> String {
    if fragment.is_empty() {
        return String::new();
    }
    if indent.is_empty() {
        return fragment.to_string();
    }

    let mut out = String::with_capacity(fragment.len() + indent.len() * 4);
    let mut first = true;
    for line in fragment.split_inclusive('\n') {
        let (content, nl) = match line.strip_suffix('\n') {
            Some(c) => (c, true),
            None => (line, false),
        };
        if !first {
            // continuation lines already handled by split_inclusive
        }
        first = false;

        // Keep explicit blank lines blank (no indent pollution).
        if content.is_empty() {
            if nl {
                out.push('\n');
            }
            continue;
        }

        // If the line already starts with the desired indent, keep it.
        if content.starts_with(indent) {
            out.push_str(content);
        } else {
            // Strip any leading spaces/tabs the template used, then re-apply.
            let stripped = content.trim_start_matches([' ', '\t']);
            out.push_str(indent);
            out.push_str(stripped);
        }
        if nl {
            out.push('\n');
        }
    }
    out
}

/// Prefix a fragment with a newline (when needed) and interpolate indent for
/// an Inject splice that lands immediately after `insert_at`.
pub fn prepare_injection_fragment(source: &str, insert_at: usize, fragment: &str) -> String {
    let indent = leading_indent_at(source, insert_at.saturating_sub(1).min(source.len()));
    let body = interpolate_fragment(fragment.trim_start_matches('\n'), &indent);
    let needs_leading_nl = insert_at > 0
        && source
            .as_bytes()
            .get(insert_at.saturating_sub(1))
            .copied()
            .is_some_and(|b| b != b'\n');
    if needs_leading_nl {
        format!("\n{body}")
    } else if insert_at > 0
        && source.as_bytes().get(insert_at.saturating_sub(1)).copied() == Some(b'\n')
    {
        // Already on a fresh line — keep fragment as-is (optionally indented).
        if indent.is_empty() {
            body
        } else if body.starts_with(&indent) || body.is_empty() {
            body
        } else {
            format!("{indent}{body}")
        }
    } else {
        body
    }
}

/// Strict string comparison: bytes outside `[start, end)` in `original` must
/// equal bytes outside the replacement hole in `modified`.
pub fn assert_outside_byte_identity(
    original: &str,
    modified: &str,
    start_byte: usize,
    end_byte: usize,
    replacement_len: usize,
) -> Result<(), FidelityError> {
    if end_byte < start_byte || end_byte > original.len() {
        return Err(FidelityError::SpanOutOfRange {
            start_byte,
            end_byte,
            source_len: original.len(),
        });
    }
    let expected_len = original.len() - (end_byte - start_byte) + replacement_len;
    if modified.len() != expected_len {
        // Length drift implies surrounding bytes shifted incorrectly.
        if original.as_bytes().get(..start_byte) != modified.as_bytes().get(..start_byte) {
            return Err(FidelityError::PrefixMutated { start_byte });
        }
        return Err(FidelityError::SuffixMutated { end_byte });
    }
    if original.as_bytes()[..start_byte] != modified.as_bytes()[..start_byte] {
        return Err(FidelityError::PrefixMutated { start_byte });
    }
    let mod_suffix_at = start_byte + replacement_len;
    if original.as_bytes()[end_byte..] != modified.as_bytes()[mod_suffix_at..] {
        return Err(FidelityError::SuffixMutated { end_byte });
    }
    Ok(())
}

/// Verify every splice in a multi-edit plan preserved outside-span identity.
///
/// Edits must be described in **original** source coordinates (pre-apply), and
/// `modified` must be the buffer after all splices. Spans must be
/// non-overlapping.
pub fn assert_multi_edit_outside_identity(
    original: &str,
    modified: &str,
    edits: &[(SourceSpan, usize)],
) -> Result<(), FidelityError> {
    if edits.is_empty() {
        if original == modified {
            return Ok(());
        }
        return Err(FidelityError::PrefixMutated { start_byte: 0 });
    }

    // Walk original and modified in lock-step across outside segments.
    let mut ordered = edits.to_vec();
    ordered.sort_by_key(|(span, _)| span.start_byte);

    let mut orig_cursor = 0usize;
    let mut mod_cursor = 0usize;
    for (span, repl_len) in &ordered {
        if span.start_byte < orig_cursor || span.end_byte > original.len() {
            return Err(FidelityError::SpanOutOfRange {
                start_byte: span.start_byte,
                end_byte: span.end_byte,
                source_len: original.len(),
            });
        }
        let outside = &original.as_bytes()[orig_cursor..span.start_byte];
        let mod_outside = modified
            .as_bytes()
            .get(mod_cursor..mod_cursor + outside.len())
            .ok_or(FidelityError::PrefixMutated {
                start_byte: span.start_byte,
            })?;
        if outside != mod_outside {
            return Err(FidelityError::PrefixMutated {
                start_byte: span.start_byte,
            });
        }
        mod_cursor += outside.len() + repl_len;
        orig_cursor = span.end_byte;
    }
    if original.as_bytes()[orig_cursor..] != modified.as_bytes()[mod_cursor..] {
        return Err(FidelityError::SuffixMutated {
            end_byte: orig_cursor,
        });
    }
    Ok(())
}

/// Split source into lines **without** dropping a trailing empty line marker
/// inconsistently — lines keep their content sans `\n`.
pub fn split_lines(source: &str) -> Vec<&str> {
    if source.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<&str> = source.split('\n').collect();
    // If source ends with `\n`, split yields a trailing empty — keep it so
    // line counts match editor conventions for suffix compares. If it does
    // not, the last element is the final unterminated line.
    if source.ends_with('\n') {
        // trailing empty from split is meaningful for "file ends with newline"
        // but for locality checks we compare content lines; drop the artifactual
        // empty so row indices match Tree-sitter (last content line = end_row).
        if lines.last() == Some(&"") {
            lines.pop();
        }
    }
    lines
}

/// Assert that lines outside structural-command row spans stay identical
/// (DoD: sibling spacing/comments never appear as edits).
///
/// Preserved original lines (not covered by a non-empty replace/excise span)
/// must appear in order inside `modified`. Injected lines may intervene;
/// reformatting a sibling line breaks the match. Combined with
/// [`assert_multi_edit_outside_identity`], this guarantees unified diffs only
/// reflect structural-command targets.
pub fn assert_diff_local_to_spans(
    original: &str,
    modified: &str,
    spans: &[SourceSpan],
) -> Result<(), FidelityError> {
    if spans.is_empty() {
        return if original == modified {
            Ok(())
        } else {
            Err(FidelityError::DiffEscapedTarget {
                touched_start: 0,
                touched_end: 0,
                span_start: 0,
                span_end: 0,
            })
        };
    }

    let orig_lines = split_lines(original);
    let mod_lines = split_lines(modified);

    let replace_spans: Vec<&SourceSpan> = spans.iter().filter(|s| !s.is_empty()).collect();
    let span_start = spans.iter().map(|s| s.start_row).min().unwrap_or(0);
    let span_end = spans.iter().map(|s| s.end_row).max().unwrap_or(0);

    let preserved: Vec<&str> = orig_lines
        .iter()
        .enumerate()
        .filter(|(i, _)| {
            !replace_spans
                .iter()
                .any(|s| *i >= s.start_row && *i <= s.end_row)
        })
        .map(|(_, line)| *line)
        .collect();

    if !is_line_supersequence(&mod_lines, &preserved) {
        return Err(FidelityError::DiffEscapedTarget {
            touched_start: span_start,
            touched_end: span_end,
            span_start,
            span_end,
        });
    }

    // Exact index-aligned prefix before the first replaced row — catches
    // sibling reformatting above the target without waiting for subsequence.
    if let Some(first_replace) = replace_spans.iter().map(|s| s.start_row).min() {
        if orig_lines.get(..first_replace) != mod_lines.get(..first_replace) {
            return Err(FidelityError::DiffEscapedTarget {
                touched_start: 0,
                touched_end: first_replace.saturating_sub(1),
                span_start,
                span_end,
            });
        }
    }

    Ok(())
}

/// True when `haystack` contains every line of `needle` in order (insertions allowed).
fn is_line_supersequence(haystack: &[&str], needle: &[&str]) -> bool {
    let mut hi = 0usize;
    for line in needle {
        while hi < haystack.len() && haystack[hi] != *line {
            hi += 1;
        }
        if hi >= haystack.len() {
            return false;
        }
        hi += 1;
    }
    true
}

/// Produce a minimal unified diff for diagnostics / DoD reporting.
pub fn unified_diff(path: &str, original: &str, modified: &str) -> String {
    if original == modified {
        return String::new();
    }
    let old_lines = split_lines(original);
    let new_lines = split_lines(modified);

    // Trim matching prefix/suffix to localize the hunk.
    let mut pre = 0usize;
    while pre < old_lines.len() && pre < new_lines.len() && old_lines[pre] == new_lines[pre] {
        pre += 1;
    }
    let mut old_end = old_lines.len();
    let mut new_end = new_lines.len();
    while old_end > pre && new_end > pre && old_lines[old_end - 1] == new_lines[new_end - 1] {
        old_end -= 1;
        new_end -= 1;
    }

    let mut out = String::new();
    out.push_str(&format!("--- a/{path}\n+++ b/{path}\n"));
    let old_count = old_end.saturating_sub(pre);
    let new_count = new_end.saturating_sub(pre);
    out.push_str(&format!(
        "@@ -{},{} +{},{} @@\n",
        pre + 1,
        old_count,
        pre + 1,
        new_count
    ));
    for line in &old_lines[pre..old_end] {
        out.push('-');
        out.push_str(line);
        out.push('\n');
    }
    for line in &new_lines[pre..new_end] {
        out.push('+');
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Build a [`FidelityReport`] after surgery completes.
pub fn evaluate_fidelity(
    path: &str,
    original: &str,
    modified: &str,
    edits: &[(SourceSpan, usize)],
) -> Result<FidelityReport, FidelityError> {
    assert_multi_edit_outside_identity(original, modified, edits)?;
    let spans_only: Vec<SourceSpan> = edits.iter().map(|(s, _)| s.clone()).collect();
    assert_diff_local_to_spans(original, modified, &spans_only)?;
    let diff = unified_diff(path, original, modified);
    let spans = edits
        .iter()
        .map(|(span, repl_len)| SpanFidelity {
            span: span.clone(),
            replacement_len: *repl_len,
            outside_identical: true,
        })
        .collect();
    Ok(FidelityReport {
        outside_identical: true,
        diff_local_to_targets: true,
        spans,
        unified_diff: diff,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_to_point_tracks_tabs_and_rows() {
        let src = "a\n\tb\nc";
        assert_eq!(byte_to_point(src, 0), (0, 0));
        assert_eq!(byte_to_point(src, 2), (1, 0)); // start of tab line
        assert_eq!(byte_to_point(src, 3), (1, 1)); // after tab
        assert_eq!(byte_to_point(src, 5), (2, 0));
    }

    #[test]
    fn outside_identity_holds_for_hole_replace() {
        let original = "AAA\nTARGET\nBBB\n";
        let start = 4;
        let end = 10; // "TARGET"
        let modified = "AAA\nNEW\nBBB\n";
        assert_outside_byte_identity(original, modified, start, end, 3).unwrap();
    }

    #[test]
    fn outside_identity_detects_sibling_reformat() {
        let original = "AAA\nTARGET\nBBB\n";
        let modified = "AAA\nNEW\nBB B\n"; // sibling mutated
        let err = assert_outside_byte_identity(original, modified, 4, 10, 3).unwrap_err();
        assert!(matches!(err, FidelityError::SuffixMutated { .. }));
    }

    #[test]
    fn diff_locality_rejects_sibling_line_edits() {
        let original = "keep\ntarget\nkeep2\n";
        let modified = "keep\nnew\nKEEP2\n";
        let span = SourceSpan::from_bytes(original, 5, 11).unwrap(); // "target"
        let err = assert_diff_local_to_spans(original, modified, &[span]).unwrap_err();
        assert!(matches!(err, FidelityError::DiffEscapedTarget { .. }));
    }

    #[test]
    fn interpolate_preserves_blank_lines_and_applies_indent() {
        let frag = "line1\n\nline2";
        let out = interpolate_fragment(frag, "\t");
        assert_eq!(out, "\tline1\n\n\tline2");
    }
}
