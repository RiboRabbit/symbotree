//! CTXPACK-2001: the packed-context discipline, generated for every client.
//!
//! `pack_context` (CTXPACK-1801) is protocol-portable — any spec-compliant MCP
//! client can call it over the existing stdio bridge. The *discipline* was not:
//! `.cursor/rules/symbotree-pack-context.mdc` is a Cursor-only surface, so a
//! Gemini CLI or Claude Code CLI session got the tool without rules
//! R1/R1b/R2..R7 and kept raw-reading files — the exact failure CTXPACK-1802
//! exists to prevent.
//!
//! There is exactly **one source of truth** (the `.mdc`) and the other delivery
//! channels are *generated* from it:
//!
//! | Channel | Consumer | Surface |
//! |---|---|---|
//! | `mdc` | Cursor Desktop / CLI / Cloud Agents | `.cursor/rules/symbotree-pack-context.mdc` (always applied) |
//! | `instructions` | Gemini CLI (appends it to the system prompt unconditionally), any client that reads `InitializeResult.instructions` | [`mcp_instructions`] via `mcp::initialize_result` |
//! | `memory_file` | Claude Code / any client with a memory file | [`memory_file`], committed at [`MEMORY_FILE_REL_PATH`] |
//!
//! Nothing here is hand-copied, so a rule added to the `.mdc` reaches every
//! client on the next build, and the drift tests below fail if a channel omits
//! a rule id or shrinks materially below the source.
//!
//! # Why generation is the fix rather than review discipline
//!
//! The CTXPACK-1802 accounting harness models exactly one client:
//! `packed_rules_tokens` was the `.mdc` alone. Cursor was billed for its
//! guidance while Gemini (via `instructions`) and Claude Code (via a memory
//! file) were not — so moving guidance to an unbilled channel would have
//! improved the headline ratio for free. `session_accounting` therefore bills
//! [`DeliveryChannelTokens::billed_tokens`], the **most expensive** channel, and
//! shrinking one channel buys nothing.

use symbotree_stream::ApproxCl100kTokenizer;

/// The canonical source of the packed-context discipline: the Cursor rules
/// file, embedded at build time so no channel can drift from what ships.
pub const PACKED_AGENT_RULES: &str =
    include_str!("../../../.cursor/rules/symbotree-pack-context.mdc");

/// Repository-relative path of the canonical rules file.
pub const RULES_REL_PATH: &str = ".cursor/rules/symbotree-pack-context.mdc";

/// Repository-relative path of the generated, portable memory-file artifact.
pub const MEMORY_FILE_REL_PATH: &str =
    "docs/project-files/08-ctxpack/CTXPACK-2001-packed-context-memory.md";

/// Command that regenerates the committed memory-file artifact.
pub const REGENERATE_COMMAND: &str =
    "cargo run -p symbotree-daemon --bin symbotree-delivery-channels -- --write";

/// Channel names reported by [`DeliveryChannelTokens`], in billing order.
pub const DELIVERY_CHANNEL_NAMES: [&str; 3] = ["mdc", "instructions", "memory_file"];

/// A generated channel may compress the source (it drops YAML frontmatter,
/// fenced JSON examples and markdown emphasis) but must not become a *summary*:
/// below this share of the canonical rules' tokens, guidance has been lost, and
/// the cheaper channel would also flatter the accounting if it were ever billed
/// on its own. Measured on the shipped rules: `instructions` lands at
/// 1,220 / 1,318 = 0.93 of the `.mdc` (it drops the YAML frontmatter and every
/// markdown decoration, and adds the truncation digest) and `memory_file` at
/// 1,396 / 1,318 = 1.06 (it adds a provenance header and inclusion note), so the
/// floor has real headroom without being decorative.
pub const MIN_CHANNEL_TOKEN_SHARE: f64 = 0.60;

/// One `## R<id> — <title>` rule section of the canonical rules file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleSection {
    /// Rule id exactly as the source spells it (`R1`, `R1b`, `R4b`, …).
    pub id: String,
    /// Rule title, without the id or the em dash.
    pub title: String,
    /// Section body, markdown, without the heading line.
    pub body: String,
}

/// Split the canonical rules file into frontmatter, preamble and rule sections.
fn split_source(source: &str) -> (String, Vec<RuleSection>) {
    // Drop the YAML frontmatter: it configures Cursor's rule engine and means
    // nothing to any other client.
    let body = match source.strip_prefix("---") {
        Some(rest) => match rest.find("\n---") {
            Some(end) => &rest[end + 4..],
            None => rest,
        },
        None => source,
    };

    let mut preamble = String::new();
    let mut sections: Vec<RuleSection> = Vec::new();
    let mut current: Option<RuleSection> = None;
    for line in body.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            if let Some(section) = current.take() {
                sections.push(section);
            }
            let (id, title) = match heading.split_once(" — ") {
                Some((id, title)) => (id.trim(), title.trim()),
                None => (heading.trim(), ""),
            };
            current = Some(RuleSection {
                id: id.to_string(),
                title: title.to_string(),
                body: String::new(),
            });
            continue;
        }
        match current.as_mut() {
            Some(section) => {
                section.body.push_str(line);
                section.body.push('\n');
            }
            None => {
                if !line.starts_with("# ") {
                    preamble.push_str(line);
                    preamble.push('\n');
                }
            }
        }
    }
    if let Some(section) = current.take() {
        sections.push(section);
    }
    (preamble.trim().to_string(), sections)
}

/// Rule sections of the canonical rules file, in source order.
pub fn rule_sections() -> Vec<RuleSection> {
    split_source(PACKED_AGENT_RULES).1
}

/// Rule ids every delivery channel must carry (`R1`, `R1b`, `R2`, …).
pub fn rule_ids() -> Vec<String> {
    rule_sections().into_iter().map(|s| s.id).collect()
}

/// Flatten one markdown rule body into prose suitable for a system prompt.
///
/// The transformation is deliberately mechanical and lossless-in-meaning:
/// fenced blocks become the single-line call shape they illustrate, bullet
/// lists are flowed into the sentence that introduces them, markdown emphasis
/// is dropped, and paragraphs are separated by a single space. Nothing is
/// summarized — every sentence of the source survives.
fn flatten_body(body: &str) -> String {
    let mut out = String::new();
    let mut in_fence = false;
    let mut fenced: Vec<String> = Vec::new();
    for line in body.lines() {
        if line.trim_start().starts_with("```") {
            if in_fence {
                // Keep the illustrated call shape, collapsed onto one line.
                let joined = fenced.join(" ");
                let collapsed = joined.split_whitespace().collect::<Vec<_>>().join(" ");
                if !collapsed.is_empty() {
                    push_sentence(&mut out, &collapsed);
                }
                fenced.clear();
            }
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            fenced.push(line.to_string());
            continue;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let text = trimmed
            .strip_prefix("- ")
            .map(|rest| rest.to_string())
            .unwrap_or_else(|| trimmed.to_string());
        push_sentence(&mut out, &text);
    }
    strip_markup(&out)
}

fn push_sentence(out: &mut String, text: &str) {
    if !out.is_empty() && !out.ends_with(' ') {
        out.push(' ');
    }
    out.push_str(text);
}

/// Drop markdown emphasis / code fencing so the text reads as plain prose.
/// Identifiers keep their spelling; only the decoration goes.
fn strip_markup(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '`' => {}
            '*' => {
                if chars.peek() == Some(&'*') {
                    chars.next();
                }
            }
            _ => out.push(ch),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Shortest `InitializeResult.instructions` truncation limit measured across
/// shipped clients: Claude Code CLI 2.1.220 truncates server instructions at
/// 2,048 characters (`Server instructions truncated from N to 2048 chars`),
/// while Gemini CLI 0.53.1 appends the whole string. The generated channel is
/// 5,712 characters, so it is *ordered* for the truncating case — a digest of
/// every rule id comes first, then the rules in source order, so a client that
/// cuts at 2,048 still receives every id plus R1/R1b/R2 in full. Clients with a
/// memory file should use [`memory_file`] instead, which has no such cap.
pub const INSTRUCTIONS_TRUNCATION_CHARS: usize = 2_048;

/// Server facts a client needs before it can use the tools at all. Kept beside
/// the generated rules because `instructions` is the only automatic channel for
/// clients without a rules file, so it has to stand alone.
const INSTRUCTIONS_HEADER: &str = "Symbotree MCP daemon. Authenticate with Bearer token. \
Tools: execute_ast_surgery, query_ast_node, run_sast_scan, attach_bpftime_probes, \
list_probe_targets, detach_bpftime_probes, trace_object_staleness, list_stale_objects, \
inject_usdt_markers, attach_usdt_probes, drain_probe_telemetry, list_telemetry_events, \
list_heal_queue, ingest_heal_queue, run_closed_loop, list_promote_status, pack_context, \
dispatch_workflow, list_workflow_runs, get_workflow_run, get_workflow_logs, cancel_workflow_run. \
pack_context is the one read-only code-reading tool and the default way to read code. \
All tool replies are capped by a response token budget; oversized replies return \
clamped: true. The rules below are generated from \
.cursor/rules/symbotree-pack-context.mdc and are the whole discipline.";

/// The `InitializeResult.instructions` string (CTXPACK-2001 channel 2).
///
/// Gemini CLI appends this to its system prompt unconditionally, so it is the
/// *only* automatic channel for that client — and, since CTXPACK-2001, it is
/// billed by the accounting harness like every other channel.
pub fn mcp_instructions() -> String {
    let sections = rule_sections();
    let mut out = String::from(INSTRUCTIONS_HEADER);
    // Digest first, from the source headings alone: a client that truncates at
    // INSTRUCTIONS_TRUNCATION_CHARS still learns every rule id exists.
    out.push_str(" Rules:");
    for section in &sections {
        out.push(' ');
        out.push_str(&section.id);
        out.push(' ');
        out.push_str(&strip_markup(&section.title));
        out.push('.');
    }
    out.push_str(" In full:");
    for section in sections {
        out.push(' ');
        out.push_str(&section.id);
        out.push(' ');
        out.push_str(&strip_markup(&section.title).to_uppercase());
        out.push_str(". ");
        out.push_str(&flatten_body(&section.body));
    }
    out
}

/// The portable memory-file artifact (CTXPACK-2001 channel 3).
///
/// Suitable for `CLAUDE.md` / `GEMINI.md` / any non-rules client: the canonical
/// rules verbatim, minus the Cursor-only YAML frontmatter, plus a provenance
/// header naming the generator so nobody edits the copy instead of the source.
pub fn memory_file() -> String {
    let (preamble, sections) = split_source(PACKED_AGENT_RULES);
    let mut out = String::new();
    out.push_str(&format!(
        "<!-- CTXPACK-2001 generated channel: do not edit.\n     \
         Source: {RULES_REL_PATH}\n     Regenerate: {REGENERATE_COMMAND} -->\n\n"
    ));
    out.push_str("# Symbotree packed context — portable agent memory\n\n");
    out.push_str(
        "Include this file (or paste it) in any MCP client without a rules file: \
         `CLAUDE.md`, `GEMINI.md`, a project memory, or a pinned system prompt. \
         It carries the same rule ids Cursor gets from \
         `.cursor/rules/symbotree-pack-context.mdc`.\n\n",
    );
    out.push_str(&preamble);
    out.push_str("\n\n");
    for section in sections {
        out.push_str(&format!("## {} — {}\n\n", section.id, section.title));
        out.push_str(section.body.trim());
        out.push_str("\n\n");
    }
    out
}

/// Per-channel token cost of the packed-context discipline.
///
/// [`Self::billed_tokens`] is the maximum across channels: the DoD is gated on
/// the most expensive delivery path, so moving guidance from the `.mdc` to
/// `instructions` or a memory file can never improve the headline ratio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryChannelTokens {
    pub mdc: usize,
    pub instructions: usize,
    pub memory_file: usize,
    pub billed_channel: &'static str,
    pub billed_tokens: usize,
}

/// Measure every delivery channel with the STREAM-304 `approx_cl100k`
/// tokenizer — the same tokenizer the rest of the accounting uses.
pub fn delivery_channel_tokens() -> DeliveryChannelTokens {
    let tokenizer = ApproxCl100kTokenizer;
    let mdc = tokenizer.count(PACKED_AGENT_RULES);
    let instructions = tokenizer.count(&mcp_instructions());
    let memory = tokenizer.count(&memory_file());
    let (billed_channel, billed_tokens) = [
        (DELIVERY_CHANNEL_NAMES[0], mdc),
        (DELIVERY_CHANNEL_NAMES[1], instructions),
        (DELIVERY_CHANNEL_NAMES[2], memory),
    ]
    .into_iter()
    .max_by_key(|(_, tokens)| *tokens)
    .unwrap_or((DELIVERY_CHANNEL_NAMES[0], mdc));
    DeliveryChannelTokens {
        mdc,
        instructions,
        memory_file: memory,
        billed_channel,
        billed_tokens,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> std::path::PathBuf {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(std::path::Path::parent)
            .expect("workspace root")
            .to_path_buf()
    }

    #[test]
    fn rule_sections_cover_every_shipped_rule_id() {
        let ids = rule_ids();
        for expected in ["R1", "R1b", "R2", "R3", "R4", "R4b", "R5", "R6", "R7"] {
            assert!(
                ids.iter().any(|id| id == expected),
                "missing {expected} in {ids:?}"
            );
        }
        // Parsing must not invent sections: every id maps to a `## ` heading.
        for section in rule_sections() {
            assert!(
                PACKED_AGENT_RULES.contains(&format!("## {} — {}", section.id, section.title)),
                "section {} was not parsed from a source heading",
                section.id
            );
            assert!(
                !section.body.trim().is_empty(),
                "empty body for {}",
                section.id
            );
        }
    }

    /// The drift guard: a channel that omits a rule id, or that shrinks
    /// materially below the source, is no longer the same discipline.
    #[test]
    fn every_channel_carries_every_rule_and_is_not_materially_cheaper() {
        let ids = rule_ids();
        let instructions = mcp_instructions();
        let memory = memory_file();
        for id in &ids {
            assert!(
                instructions.contains(id.as_str()),
                "instructions channel omits rule {id}"
            );
            assert!(
                memory.contains(id.as_str()),
                "memory_file channel omits rule {id}"
            );
        }
        let channels = delivery_channel_tokens();
        let floor = (channels.mdc as f64 * MIN_CHANNEL_TOKEN_SHARE) as usize;
        assert!(
            channels.instructions >= floor,
            "instructions channel is materially cheaper than the rules it mirrors: \
             {} < {floor} ({}% of {})",
            channels.instructions,
            (MIN_CHANNEL_TOKEN_SHARE * 100.0) as usize,
            channels.mdc
        );
        assert!(
            channels.memory_file >= floor,
            "memory_file channel is materially cheaper than the rules it mirrors: \
             {} < {floor}",
            channels.memory_file
        );
        // The billed channel is the most expensive one, so shrinking a single
        // channel can never improve the accounting.
        assert_eq!(
            channels.billed_tokens,
            channels
                .mdc
                .max(channels.instructions)
                .max(channels.memory_file)
        );
        assert!(DELIVERY_CHANNEL_NAMES.contains(&channels.billed_channel));
    }

    /// `instructions` is the only automatic channel for Gemini CLI, so R1b's
    /// quantified carve-out and R4's once-per-session prefix rule have to be in
    /// it verbatim rather than merely referenced.
    #[test]
    fn instructions_carry_the_measured_carve_out_and_the_prefix_rule() {
        let instructions = mcp_instructions();
        assert!(instructions.contains("R1b"));
        assert!(
            instructions.contains("2,300"),
            "R1b's measured first-call threshold must survive generation"
        );
        assert!(instructions.contains("break-even is turn"));
        assert!(instructions.contains("R4"));
        assert!(instructions.contains("symbotree-stream-schema-v1"));
        assert!(instructions.to_lowercase().contains("once per session"));
        // Generated prose, not markdown: no fences or emphasis reach a system
        // prompt that is billed on every request.
        assert!(!instructions.contains("```"));
        assert!(!instructions.contains("**"));
        assert!(!instructions.contains('`'));
    }

    /// Claude Code CLI truncates server instructions at 2,048 characters, so the
    /// channel is ordered rather than merely complete: the leading digest and the
    /// behaviour-changing rules have to survive the cut.
    #[test]
    fn instructions_survive_the_shortest_client_truncation() {
        let instructions = mcp_instructions();
        assert!(
            instructions.len() > INSTRUCTIONS_TRUNCATION_CHARS,
            "if the whole channel fits, this ordering guard is no longer needed"
        );
        let head = &instructions[..INSTRUCTIONS_TRUNCATION_CHARS];
        for id in rule_ids() {
            assert!(
                head.contains(&id),
                "rule {id} falls outside the first {INSTRUCTIONS_TRUNCATION_CHARS} chars, \
                 so a truncating client never learns it exists"
            );
        }
        // The two facts a client cannot infer: R1b's measured carve-out and R4's
        // once-per-session prefix.
        assert!(
            head.contains("2,300"),
            "R1b's threshold must survive truncation"
        );
        assert!(
            head.to_lowercase().contains("once per session"),
            "R4's prefix rule must survive truncation"
        );
        assert!(head.contains("pack_context"));
    }

    /// The committed memory-file artifact is generated, so it must match.
    #[test]
    fn committed_memory_file_artifact_is_not_stale() {
        let path = repo_root().join(MEMORY_FILE_REL_PATH);
        let committed = std::fs::read_to_string(&path).unwrap_or_else(|err| {
            panic!("missing generated artifact {MEMORY_FILE_REL_PATH}: {err}")
        });
        assert_eq!(
            committed,
            memory_file(),
            "{MEMORY_FILE_REL_PATH} drifted from {RULES_REL_PATH}; regenerate with: \
             {REGENERATE_COMMAND}"
        );
    }

    #[test]
    fn generated_channels_never_leak_a_secret_or_widen_the_edge() {
        for channel in [mcp_instructions(), memory_file()] {
            assert!(!channel.contains("SYMBOTREE_ALLOW_TOOLS=all\n"));
            assert!(!channel.contains("-----BEGIN"));
            // R7 must keep telling every client the edge stays inspection-only.
            assert!(channel.contains("autonomy-edge"));
        }
    }
}
