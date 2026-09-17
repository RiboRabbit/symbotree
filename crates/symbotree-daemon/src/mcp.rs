//! MCP-compliant tool definitions for the Symbotree RPC daemon (CLI-1102).
//!
//! Tools map onto the CLI-1101 platform surface:
//! - `execute_ast_surgery` → `symbotree patch --intent` / Local AST Surgery
//! - `query_ast_node` → `symbotree hash` / CACHE-201 node lookup
//! - `run_sast_scan` → `symbotree scan` / CACHE-202 differential invalidation
//!
//! INSTRUMENT-601 adds userspace bpftime probe tools:
//! - `attach_bpftime_probes` / `list_probe_targets` / `detach_bpftime_probes`
//!
//! INSTRUMENT-602 adds object staleness / exception-path tools:
//! - `trace_object_staleness` / `list_stale_objects`
//! - `drain_probe_telemetry` / `list_telemetry_events` (INSTRUMENT-604)
//!
//! INSTRUMENT-603 adds JIT/GC USDT tools:
//! - `inject_usdt_markers` / `attach_usdt_probes`
//!
//! AUTONOMY-1504 adds durable self-heal queue tools:
//! - `list_heal_queue` / `ingest_heal_queue`
//!
//! CTXPACK-1801 adds the read-only session-context-packing tool:
//! - `pack_context` (comprehend/edit/land/roam/travel/probe/quest modes over
//!   STREAM-301..304 + CACHE-201..204 + WORLD-3302..3304 world session, with a
//!   response budget clamp applied at the
//!   `platform::dispatch_tool_with_probes` single dispatch point for every
//!   tool reply, not just `pack_context`).

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// MCP protocol version advertised by `initialize`.
pub const MCP_PROTOCOL_VERSION: &str = "2024-11-05";

/// MCP tool descriptor (`tools/list` payload element).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct McpTool {
    pub name: String,
    pub description: String,
    #[serde(rename = "inputSchema")]
    pub input_schema: Value,
}

/// Canonical MCP tool catalog for Symbotree agents.
pub fn mcp_tools() -> Vec<McpTool> {
    vec![
        McpTool {
            name: "execute_ast_surgery".into(),
            description: "Apply Local AST Surgery (DECODER-501..504) against \
                NodeHash targets via SMT-approved SurgeryIntent payloads. Maps \
                to `symbotree patch --intent`. Admission stays behind \
                ENGINE-402/403 when smt_gate is true; Stage 4 Deny triggers \
                O(1) rollback. MCP default dry_run=true returns modified_source \
                without durable write; pass apply=true to persist. `applied` \
                never claims durable success when bytes were not written. \
                KERNEL-4202: no `path` argument — address the file by `node_id` \
                / `hash` after observe (`query_ast_node` / `pack_context`). \
                Hostile `path`/`paths` JSON → ok=false refuse_code=apply_path_forbidden \
                (not silent coerce). LIVE-0011: missing name → \
                refuse_code=surgery_target_not_found."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "node_id": {
                        "type": "integer",
                        "description": "KERNEL-4202: cached Tree-sitter node id from query_ast_node. \
                            Required with hash when BoundPath is not already in-process. \
                            Paths stay daemon-side (epoch list)."
                    },
                    "hash": {
                        "type": "string",
                        "description": "KERNEL-4202: structural H_node hex from query_ast_node / pack edit. \
                            Combined with node_id to mint BoundPath from epoch_paths()."
                    },
                    "intent_json": {
                        "type": "string",
                        "description": "SurgeryIntent JSON (object, array, or file path). \
                            When omitted, constructs RawSQLExecution → parameterized_query."
                    },
                    "target_name": {
                        "type": "string",
                        "description": "Named AST subtree when intent_json is omitted. \
                            LIVE-0011: missing name → ok=false refuse_code=surgery_target_not_found \
                            + recovery_hint (not opaque -32000).",
                        "default": "RawSQLExecution"
                    },
                    "replacement_kind": {
                        "type": "string",
                        "description": "replacement_kind for constructed Replace intents. \
                            LIVE-0010 + AGENT-3704: K_core×{c,cpp,java,js,python,rust} \
                            (incl. rust×parameterized_query/secure_copy) have local templates; \
                            unsupported (language,kind) → ok=false \
                            refuse_code=language_unsupported_codegen + recovery_hint \
                            (applied=0, persisted=false; not free-text-only / not -32000).",
                        "default": "parameterized_query"
                    },
                    "smt_gate": {
                        "type": "boolean",
                        "description": "Require ENGINE-402/403 SMT admission before splicing",
                        "default": false
                    },
                    "compile": {
                        "type": "boolean",
                        "description": "Verify rewritten source with gcc/javac",
                        "default": false
                    },
                    "dry_run": {
                        "type": "boolean",
                        "description": "MCP default true: compute intents/fidelity/modified_source \
                            without writing durable bytes or claiming applied≥1",
                        "default": true
                    },
                    "apply": {
                        "type": "boolean",
                        "description": "When true, attempt a durable/session write (forces dry_run=false). \
                            applied only counts when bytes persist or enter session pending honestly",
                        "default": false
                    },
                    "world_id": {
                        "type": "string",
                        "description": "WORLD-3605: when set with agent_id on apply, durable write is lease-gated"
                    },
                    "agent_id": {
                        "type": "string",
                        "description": "WORLD-3605: agent identity for lease admission on apply"
                    },
                    "caller_tenant_world": {
                        "type": "string",
                        "description": "WORLD-3605: optional tenant world id for cross-tenant refuse"
                    },
                    "root": {
                        "type": "string",
                        "description": "Repository root for WorldCommit lease lookup (default .)"
                    },
                    "cache": {
                        "type": "string",
                        "description": "Optional SQLite AST cache path"
                    },
                    "media_patch": {
                        "type": "object",
                        "description": "AGENT-3707: non-AST media adapter patch (media_adapter_v1). \
                            RFC6902-class ops for JSON/YAML or Markdown heading-hub splice. \
                            Lockfile-class paths refuse mutate (applied=0). Not a new MCP tool."
                    },
                    "working_set_cost": {
                        "type": "integer",
                        "description": "AGENT-3707: sum c(v) already held; media admits iff sum c + c_m <= B"
                    },
                    "budget_tokens": {
                        "type": "integer",
                        "description": "AGENT-3707: budget B for media cost honesty (default response budget)"
                    },
                    "splice_ir": {
                        "type": "object",
                        "description": "AGENT-3706: novel splice IR when replacement_kind=ast_splice_v1"
                    }
                },
                "required": []
            }),
        },
        McpTool {
            name: "query_ast_node".into(),
            description: "Parse a source file, persist H_node hashes into the \
                SQLite AST cache, and query a node by structural hash, node id, \
                or display name. Maps to `symbotree hash` / CACHE-201 lookups. \
                COGARCH-3525 optimal locate+edit path: call with `name` (or \
                hash/node_id), then `pack_context` mode=edit with the returned \
                hash+node_id — do not treat a bare path-only index dump as a \
                successful locate (reply carries selector_absent=true / \
                path_policy=suboptimal_index_dump when no selector is given). \
                LIVE-0012: path-only page re-ranks named decl kinds ahead of \
                comment preamble within fixed L=100 (index_rank=named_decl_priority; \
                kinds_filter honesty; selector_absent unchanged). \
                LIVE-0005: empty/whitespace name → ok=false refuse_code=query_name_blank; \
                named zero-match → ok=true not_found=true match_count=0."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Source file path"
                    },
                    "hash": {
                        "type": "string",
                        "description": "Structural H_node hex digest to look up"
                    },
                    "node_id": {
                        "type": "integer",
                        "description": "Cached Tree-sitter node id"
                    },
                    "name": {
                        "type": "string",
                        "description": "Named subtree identifier (function / type name). \
                            Preferred selector for the COGARCH-3525 R3 locate path. \
                            LIVE-0005: empty/whitespace name → ok=false refuse_code=query_name_blank \
                            + recovery_hint (not an index dump); named zero-match → ok=true \
                            not_found=true match_count=0 + recovery_hint."
                    },
                    "cache": {
                        "type": "string",
                        "description": "Optional SQLite AST cache path"
                    }
                },
                "required": ["path"]
            }),
        },
        McpTool {
            name: "run_sast_scan".into(),
            description: "Differential / SAST-oriented AST scan: report cached \
                subtrees invalidated by a re-parse (CACHE-202). Maps to \
                `symbotree scan`. HEAL-sast-first-parse-delta: cold-cache first \
                touch keeps `changed=true` / full-tree Added for work sizing but \
                stamps `cold_cache=true` + `content_change=false` (and aggregates \
                `cold_cache_files` / `content_change_files`) so agents do not treat \
                baseline parse as content Δ; warm identical re-scan → \
                `was_cached=true`, `changed=false`, `content_change=false`."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "paths": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Source files to scan"
                    },
                    "path": {
                        "type": "string",
                        "description": "Single source file (alias for paths=[path])"
                    },
                    "refresh": {
                        "type": "boolean",
                        "description": "Persist the fresh parse after scanning",
                        "default": false
                    },
                    "structural": {
                        "type": "boolean",
                        "description": "Compare structure only (H_node), ignoring token text",
                        "default": false
                    },
                    "cache": {
                        "type": "string",
                        "description": "Optional SQLite AST cache path"
                    }
                },
                "required": []
            }),
        },
        McpTool {
            name: "attach_bpftime_probes".into(),
            description: "INSTRUMENT-601: attach rootless bpftime userspace \
                probes solely to high-risk AST hashes (memory allocation, \
                database queries, crypto operations). Builds an IP→H_node map \
                linking binary instruction pointers back to the SQLite AST \
                cache. Never performs full-binary instrumentation. \
                LIVE-0007: prefer allowlisted debug binary \
                `.symbotree/fixtures/bpftime_attach_victim` with source \
                `.symbotree/fixtures/raw_sql.c`. LIVE-0011: missing file → \
                ok=false refuse_code=probe_binary_not_found + recovery_hint \
                (not opaque -32000). LIVE-0013: empty path/sources → \
                ok=false refuse_code=probe_sources_absent + recovery_hint \
                (not opaque -32000)."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "binary": {
                        "type": "string",
                        "description": "Compiled binary path to instrument. \
                            LIVE-0007: prefer `.symbotree/fixtures/bpftime_attach_victim` \
                            (session allowlist .symbotree/** / artifacts/**; not /usr/bin/true alone). \
                            LIVE-0011: missing file → ok=false refuse_code=probe_binary_not_found \
                            + recovery_hint (not opaque -32000; refuse shape only)."
                    },
                    "sources": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Source files whose high-risk AST nodes become probe targets. \
                            LIVE-0013: empty sources with no path → ok=false refuse_code=probe_sources_absent \
                            (not opaque -32000)."
                    },
                    "path": {
                        "type": "string",
                        "description": "Single source file (alias for sources=[path]). \
                            LIVE-0013: omit path with empty sources → probe_sources_absent."
                    },
                    "pid": {
                        "type": "integer",
                        "description": "Optional running PID for bpftime attach"
                    },
                    "cache": {
                        "type": "string",
                        "description": "Optional SQLite AST cache path"
                    }
                },
                "required": ["binary"]
            }),
        },
        McpTool {
            name: "list_probe_targets".into(),
            description: "INSTRUMENT-601: discover high-risk AST probe targets \
                (and optionally report the live IP→H_node map / attachments) \
                without attaching probes."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Source file to scan for high-risk AST sites"
                    },
                    "include_session": {
                        "type": "boolean",
                        "description": "Include live probe session / IP map snapshot",
                        "default": true
                    },
                    "cache": {
                        "type": "string",
                        "description": "Optional SQLite AST cache path"
                    }
                },
                "required": []
            }),
        },
        McpTool {
            name: "detach_bpftime_probes".into(),
            description: "INSTRUMENT-601: detach all userspace bpftime probes \
                and clear the IP→H_node map."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {},
                "required": []
            }),
        },
        McpTool {
            name: "trace_object_staleness".into(),
            description: "INSTRUMENT-602: map dynamic heap allocations onto \
                structural AST identities (#OBJ_* / H_node), detect objects \
                orphaned past their structural lifecycle, and extract the \
                exact exception path / unhandled catch branch that caused the \
                leak (not just a raw memory address)."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Source file to analyze for heap→AST staleness / exception leaks"
                    },
                    "cache": {
                        "type": "string",
                        "description": "Optional SQLite AST cache path"
                    }
                },
                "required": ["path"]
            }),
        },
        McpTool {
            name: "list_stale_objects".into(),
            description: "INSTRUMENT-602: list currently orphaned heap objects \
                from the live probe session (structural #OBJ_* identities and \
                allocation H_node hashes)."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Optional source file; when set, refresh staleness tracing first"
                    },
                    "cache": {
                        "type": "string",
                        "description": "Optional SQLite AST cache path"
                    }
                },
                "required": []
            }),
        },
        McpTool {
            name: "inject_usdt_markers".into(),
            description: "INSTRUMENT-603: identify high-risk AST nodes in a \
                JIT/GC language (Java / JavaScript) and inject USDT NOP \
                markers into the AST prior to local compilation. Markers add \
                zero structural logic and provide static attach anchors. \
                LIVE-0011: non-JIT language → ok=false refuse_code=usdt_language_unsupported \
                + recovery_hint (structured skip; not opaque -32000). \
                LIVE-0008: prefer allowlisted `.symbotree/fixtures/gc_heavy_app.js`; \
                missing JIT under allowlist → ok=false refuse_code=usdt_source_not_found \
                (not session-cache-miss -32000)."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "JIT source file (Java / JavaScript). \
                            LIVE-0011: rust/c/cpp → ok=false refuse_code=usdt_language_unsupported. \
                            LIVE-0008: allowlisted fixture `.symbotree/fixtures/gc_heavy_app.js`; \
                            missing path → usdt_source_not_found."
                    },
                    "write": {
                        "type": "boolean",
                        "description": "Persist modified source to path",
                        "default": false
                    },
                    "cache": {
                        "type": "string",
                        "description": "Optional SQLite AST cache path"
                    }
                },
                "required": ["path"]
            }),
        },
        McpTool {
            name: "attach_usdt_probes".into(),
            description: "INSTRUMENT-603: inject USDT NOPs (optional) and attach \
                bpftime probes to static USDT markers rather than physical \
                memory addresses so GC/JIT address shifts cannot break linkage. \
                LIVE-0011: non-JIT language → ok=false refuse_code=usdt_language_unsupported \
                + recovery_hint (structured skip; not opaque -32000). \
                LIVE-0008: prefer allowlisted `.symbotree/fixtures/gc_heavy_app.js`; \
                missing JIT → ok=false refuse_code=usdt_source_not_found."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "JIT source file (Java / JavaScript). \
                            LIVE-0011: rust/c/cpp → ok=false refuse_code=usdt_language_unsupported. \
                            LIVE-0008: allowlisted fixture `.symbotree/fixtures/gc_heavy_app.js`."
                    },
                    "binary": {
                        "type": "string",
                        "description": "Optional compiled artifact path for session metadata"
                    },
                    "pid": {
                        "type": "integer",
                        "description": "Optional running PID"
                    },
                    "inject": {
                        "type": "boolean",
                        "description": "Run USDT NOP injection before attach",
                        "default": true
                    },
                    "cache": {
                        "type": "string",
                        "description": "Optional SQLite AST cache path"
                    }
                },
                "required": ["path"]
            }),
        },
        McpTool {
            name: "drain_probe_telemetry".into(),
            description: "INSTRUMENT-604 / OPT-ringbuf-drain-observe: asynchronously \
                drain the lock-free eBPF ring buffer of Stage 4 Z3 failures and \
                staleness / H_node failure traces for offline post-mortem analysis. \
                Never blocks probe emit paths (drop-on-full backpressure). Reply \
                stamps process-local Instant drain_latency_ns / drain_latency_p95_ns \
                plus emitted/dropped/pending honesty (mcp_tools_new=0; no new tool)."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "max": {
                        "type": "integer",
                        "description": "Maximum events to drain (default: all pending)",
                        "default": 0
                    }
                },
                "required": []
            }),
        },
        McpTool {
            name: "list_telemetry_events".into(),
            description: "INSTRUMENT-604: peek ring-buffer stats and optionally \
                drain a bounded batch of pending telemetry events (same async \
                queue as drain_probe_telemetry)."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "drain": {
                        "type": "boolean",
                        "description": "When true, drain events in addition to returning stats",
                        "default": false
                    },
                    "max": {
                        "type": "integer",
                        "description": "Maximum events to drain when drain=true",
                        "default": 1024
                    }
                },
                "required": []
            }),
        },
        McpTool {
            name: "list_heal_queue".into(),
            description: "AUTONOMY-1504: query the durable self-heal queue \
                (bugs/regressions from soak, CI, SAST, ring-buffer, failing \
                tests). Returns classified items with owning component and \
                reproduction steps. Read-only against source."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "queue": {
                        "type": "string",
                        "description": "Optional durable queue JSON path \
                            (default: SYMBOTREE_HEAL_QUEUE or .symbotree/heal-queue.json)"
                    },
                    "root": {
                        "type": "string",
                        "description": "Repository root used to resolve the default queue path",
                        "default": "."
                    },
                    "classification": {
                        "type": "string",
                        "description": "Optional filter: bug_fix | performance_optimize | architectural_debt"
                    },
                    "component": {
                        "type": "string",
                        "description": "Optional owning-component filter"
                    }
                },
                "required": []
            }),
        },
        McpTool {
            name: "ingest_heal_queue".into(),
            description: "AUTONOMY-1504: ingest soak/CI/SAST/telemetry/test                 failure artifacts into the durable self-heal queue. Optionally                 inject the known-bug fixture. Does not mutate source; queue JSON                 only."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "queue": {
                        "type": "string",
                        "description": "Optional durable queue JSON path"
                    },
                    "root": {
                        "type": "string",
                        "description": "Repository root",
                        "default": "."
                    },
                    "inject_bug": {
                        "type": "boolean",
                        "description": "Inject samples/heal-queue/known_bug.rs fixture",
                        "default": false
                    },
                    "ingest_samples": {
                        "type": "boolean",
                        "description": "Ingest samples/heal-queue synthetic failure suite",
                        "default": false
                    },
                    "soak_summary": {
                        "type": "string",
                        "description": "Path to soak summary.json"
                    },
                    "ci_report": {
                        "type": "string",
                        "description": "Path to CI flake/failure report JSON"
                    },
                    "sast": {
                        "type": "string",
                        "description": "Path to SAST SARIF / findings JSON"
                    },
                    "telemetry": {
                        "type": "string",
                        "description": "Path to telemetry JSON / JSONL"
                    },
                    "test_report": {
                        "type": "string",
                        "description": "Path to failing-test report JSON"
                    },
                    "persist": {
                        "type": "boolean",
                        "description": "Persist queue to disk",
                        "default": true
                    }
                },
                "required": []
            }),
        },
        McpTool {
            name: "run_closed_loop".into(),
            description: "AUTONOMY-1506: Cursor-driven closed-loop \
                analyze→queue→heal→verify→promote against the soak deployment. \
                dry_run (default) emits a plan only; apply=true materializes \
                PR artifacts in a sandbox fork/branch without force-pushing \
                main. Regression rolls back the sandbox cleanly."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "root": {
                        "type": "string",
                        "description": "Repository root",
                        "default": "."
                    },
                    "queue": {
                        "type": "string",
                        "description": "Optional durable heal-queue JSON path"
                    },
                    "demo": {
                        "type": "boolean",
                        "description": "Build DoD heal queue and run shadow self-heal",
                        "default": false
                    },
                    "dry_run": {
                        "type": "boolean",
                        "description": "Plan-only mode (default true)",
                        "default": true
                    },
                    "apply": {
                        "type": "boolean",
                        "description": "Materialize sandbox PR artifacts (never mutates main)",
                        "default": false
                    },
                    "skip_heal": {
                        "type": "boolean",
                        "description": "Skip heal stage",
                        "default": false
                    },
                    "force_regression": {
                        "type": "boolean",
                        "description": "Simulate CI regression to exercise rollback",
                        "default": false
                    },
                    "overseer_hooks": {
                        "type": "boolean",
                        "description": "Emit optional OVERSEER compliance hook artifacts",
                        "default": true
                    },
                    "artifact_dir": {
                        "type": "string",
                        "description": "Shadow heal artifact directory"
                    },
                    "sandbox_dir": {
                        "type": "string",
                        "description": "Sandbox directory for promote PR artifacts"
                    },
                    "branch_prefix": {
                        "type": "string",
                        "description": "Branch name prefix for heal PRs",
                        "default": "autonomy/heal"
                    },
                    "persist_status": {
                        "type": "boolean",
                        "description": "Persist promote-status JSON",
                        "default": true
                    },
                    "world_id": {
                        "type": "string",
                        "description": "WORLD-3605: when set with agent_id on apply, sandbox materialization is lease-gated"
                    },
                    "agent_id": {
                        "type": "string",
                        "description": "WORLD-3605: agent identity for lease admission on apply"
                    },
                    "caller_tenant_world": {
                        "type": "string",
                        "description": "WORLD-3605: optional tenant world id for cross-tenant refuse"
                    }
                },
                "required": []
            }),
        },
        McpTool {
            name: "pack_context".into(),
            description: "CTXPACK-1801: read-only session context packing. \
                `comprehend` (default) returns the STREAM-301..304 \
                thresholded symbol stream (op[+name] lines only; hashes and \
                token text never reach the LLM payload) plus token metrics \
                {raw_tokens, stream_tokens, reduction_ratio, context_loss}. \
                `edit` requires exactly one H_node `hash` and returns \
                verbatim bytes for that subtree only (from the CACHE-201 \
                span) plus a packed neighborhood stream; it refuses \
                multi-file or whole-file dumps. H_node is structural, so one \
                hash can match several sites in a file: pass the `node_id` \
                reported by query_ast_node (or a `content_hash`) to name one, \
                otherwise the call is refused with its candidate spans and \
                the reply echoes node_id / content_hash / hash_match_count. \
                WORLD-3302 adds `land` (budgeted continent atlas + hubs) and `roam` (Approx-PPR horizon patch) on the same tool with world_id/since/H(S)/focus. \
                WORLD-3303 adds `travel` (Dijkstra/A* on Cargo+bridge meta-graph; waypoints + dest hubs) and `probe` (k-hop corridor around a travel path; default k=1) with policy fast|safe|hunt. \
                WORLD-3304 adds `quest` (contextual σ tint under explore|security|heal|latency) plus κ/Φ/α on land/roam/travel/probe loci. \
                WORLD-3305 adds `evolve` (CACHE structural Δ → Pack → Merge → Evict_B → Merkle H(S); patch only, never re-land). \
                WORLD-4014 adds evolve `edge_delta` (EXTRACTED add/remove + optional INFERRED added, Evict_B-bounded; AMBIGUOUS counts-only; no new tool). \
                WORLD-4012 tints land/roam/quest hub JSON with `community_id` / `cohesion` / builtin-noise-filtered `god_degree` (Cheeger sweep over StructuralGraph; continents stay crate atlas; community is a tie-break only; no extra MCP tools). \
                COGARCH-3512 adds `merge` (same-tenant CRDT ⊔ of peer world horizons; cross-tenant refuse; Evict_B). \
                COGARCH-3513 adds E6 sticky atlas envelope on `land` (host-affinity pin + continent blast-radius \
                rehydrate via focus `sticky:<world_id>`; single-host PoC when E4 absent; cross-tenant refuse). \
                COGARCH-3514 adds E∞ Cov soak honesty on land/roam/evolve (cumulative working-set hub coverage under B). \
AGENT-3708 schedules unseen-hub soak via focus token `soak_force_unseen` on roam (not a new mode): force next unseen corpus hubs until cum_hub_cov≥0.45 or L_bar>τ_L honest abort; unique-hub / meets_floor honesty. \
                COGARCH-3515 adds guarded online plasticity honesty envelope on land/roam/evolve (Cal gate + LOAD=0 / PLASTICITY=0 fail-closed; session overlay; not a new mode). \
                COGARCH-3516 extends the plasticity envelope with ontology σ tint fields (tint_applied / tint_contexts) when LOAD≠0 ∧ PLASTICITY ∧ Cal ∧ overlay; fail-closed under CI pins; not a new mode. \
                COGARCH-3517 adds durable plastic artifact honesty fields on the same plasticity envelope (durable_loaded / durable_written / promote_ready; separate sigma-weights-plastic-v1.json; never silent maturity overwrite; not a new mode). \
                COGARCH-3518 extends the plasticity envelope with E4-gated multi-host plastic sync honesty (sync_ticket / sync_applied / sync_mode shared_fs|lww|refused; same-tenant only; never maturity overwrite; not a new mode). \
                COGARCH-3519 extends the plasticity envelope with remote plane_split plastic RPC / E4 bit-identity honesty (remote_ticket / sync_mode plane_split_rpc / sync_transport / sync_rpc_ok / sync_bit_identical; hash-audited peer-path; never maturity overwrite; not a new mode). COGARCH-3520 extends the plasticity envelope with live CLOUD-1609 session FS-RPC plastic stitch honesty (stitch_ticket / sync_transport=session_fs_rpc / sticky e4_fs_stitch=session_fs_rpc_proven; hash-audited PathResolver get/put; never maturity overwrite; not a new mode). COGARCH-3521 extends the plasticity envelope with element-wise float CRDT plastic merge honesty (crdt_ticket / sync_mode=crdt_ew / crdt_applied / crdt_rule=lww_per_coord / crdt_coords_merged / crdt_clip_ok under SYMBOTREE_PLASTIC_CRDT; same-tenant; clip-bounded; never maturity overwrite; not a new mode).                 COGARCH-3522 extends the plasticity envelope with offline maturity retrain / hash-rotated calibrated σ pin honesty (retrain_ticket; prior_hash migrate-or-refuse; never silent maturity mutation outside audited rotation; not a new mode). \
                COGARCH-3525 agent tool-use standard (no new mode): prefer query_ast_node(name)→edit for known symbols; land(budget_tokens>=3600, non-empty world_id)→roam(focus=source FILE not directory)→travel/probe for world nav; skip land for known-file SAST/heal and closed-loop status; keep world_id/session_id stable so schema_prefix emits once; on clamped=true narrow (fewer paths / higher threshold / edit-one-hash) never re-request the same payload; on context_loss=true lower threshold until false. \
                CACHE-203 secret masking is \
                applied before any packed payload leaves the daemon. The \
                static STREAM-304 schema prefix is emitted once per session \
                (first pack reply) and referenced by id afterwards. Never \
                mutates source. All tool replies (including this one) are \
                subject to the platform.rs response budget clamp; oversized \
                replies come back truncated with `clamped: true` plus \
                OPT-platform-pack-clamp `recovery_hint` / `claim_bound` \
                (prefer query_ast_node(name)→edit or threshold>=95 on mega \
                files such as platform.rs; never re-request the same payload). \
                HEAL-refuse-clamp-passthrough: structured `ok=false` + \
                `refuse_code` replies (e.g. LIVE-0004 land_budget_floor) pass \
                through even when `|R| > B` — never PackAvoid-rewrite them."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "paths": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Source files to pack (comprehend: one or more; \
                            edit: exactly one, scoping the `hash` lookup)"
                    },
                    "path": {
                        "type": "string",
                        "description": "Single source file (alias for paths=[path])"
                    },
                    "hash": {
                        "type": "string",
                        "description": "H_node structural hash for `edit` mode (required, exactly one)"
                    },
                    "node_id": {
                        "type": "integer",
                        "description": "edit mode: query_ast_node `node_id` naming which of the \
                            structurally identical `hash` matches to return (the unique selector; \
                            an ambiguous hash without it is refused)"
                    },
                    "content_hash": {
                        "type": "string",
                        "description": "edit mode: CACHE-202 content hash narrowing `hash` matches \
                            by token text (may still be shared; combine with `node_id` if so)"
                    },
                    "mode": {
                        "type": "string",
                        "enum": ["comprehend", "edit", "land", "roam", "travel", "probe", "quest", "evolve", "merge"],
                        "description": "comprehend: thresholded symbol stream (default). \
                            edit: verbatim bytes for exactly one H_node subtree. \
                            land: budgeted L0–L1 continent atlas + hubs (WORLD-3302); WORLD-4012 stamps community_id/cohesion/god_degree tint on hubs (not a second atlas). \
                            roam: Approx-PPR horizon patch under residual B (WORLD-3302); same community tint on patch loci. \
                            travel: hierarchical least-cost path on Cargo/bridge meta-graph (WORLD-3303); WORLD-4013 also binds path::name symbol endpoints via query_ast_node onto EXTRACTED/INFERRED edges (no new mode). AGENT-3740: Fluency connect/trace compiles to query_ast_node ×2 then pack_context mode=travel (no new mode, no grep). \
                            probe: k-hop corridor around a travel path; never full dest dump (WORLD-3303). \
                            quest: scored atlas/horizon under context C with κ/Φ/α/σ (WORLD-3304); WORLD-4012 community tint / god_degree is a hub-row tie-break only (continents stay crate paths). \
                            evolve: CACHE structural Δ patch + Merkle H(S) ratchet; never full re-land (WORLD-3305). WORLD-4014 `edge_delta` extracted_added/inferred_added/extracted_removed (AMBIGUOUS counts-only; not a new mode). \
                            merge: COGARCH-3512 E3 same-tenant CRDT ⊔ of peer world horizons (G-Set×LWW); refuse cross-tenant; Evict_B. \
                            land sticky envelope (COGARCH-3513): focus sticky:<world_id> rehydrates same-tenant hubs under continent blast-radius on the sticky host (E4-absent = single-host PoC). land/roam/evolve e_infinity envelope (COGARCH-3514): cumulative Cov soak under B. land/roam/evolve plasticity envelope (COGARCH-3515): guarded online plasticity honesty (Cal gate; LOAD=0 / PLASTICITY=0 fail-closed). land/roam/evolve plasticity tint fields (COGARCH-3516): plastic overlay → ontology σ tint when gates pass (tint_applied; not a new mode).                             land/roam/evolve durable plastic fields (COGARCH-3517): optional hash-audited sigma-weights-plastic-v1.json persist/reload under Cal+pins; promote_ready=false until human authorize; never maturity overwrite; not a new mode). land/roam/evolve plastic sync fields (COGARCH-3518): E4-gated same-tenant multi-host sync of plastic adapter (shared_fs|lww; refuse cross-tenant; never maturity overwrite; not a new mode). land/roam/evolve remote plane_split plastic RPC fields (COGARCH-3519): plane_split_rpc / sync_rpc_ok / sync_bit_identical under SYNC_RPC+SYNC_PEER; hash-audited; never maturity overwrite; not a new mode). land/roam/evolve live session FS-RPC plastic stitch fields (COGARCH-3520): stitch_ticket / sync_transport=session_fs_rpc / sticky e4_fs_stitch honesty under WORKSPACE_SESSION+SYNC_RPC; hash-audited PathResolver; never maturity overwrite; not a new mode). land/roam/evolve element-wise float CRDT plastic merge fields (COGARCH-3521): crdt_ticket / sync_mode=crdt_ew / crdt_applied / crdt_rule=lww_per_coord / crdt_coords_merged / crdt_clip_ok under SYMBOTREE_PLASTIC_CRDT; same-tenant; clip-bounded; never maturity overwrite; not a new mode). land/roam/evolve offline maturity retrain honesty fields (COGARCH-3522): retrain_ticket; hash-rotated calibrated pin; plastic prior_hash migrate-or-refuse; never silent maturity mutation outside audited rotation; not a new mode).",
                        "default": "comprehend"
                    },
                    "threshold": {
                        "type": "number",
                        "description": "STREAM-302 percentile cutoff (0..=100); higher drops more boilerplate",
                        "default": 80.0
                    },
                    "depth": {
                        "type": "integer",
                        "description": "edit mode: ancestor levels climbed to bound the packed neighborhood",
                        "default": 1
                    },
                    "budget_tokens": {
                        "type": "integer",
                        "description": "Per-call response token budget honored by the platform.rs \
                            dispatch-point clamp (default: daemon-wide response budget). \
                            COGARCH-3525: land/quest require budget_tokens >= 3600 \
                            (schema headroom 2200 + body 1400); lower values structured-refuse \
                            (ok=false refuse_code=land_budget_floor + recovery_hint; LIVE-0004)."
                    },
                    "session_id": {
                        "type": "string",
                        "description": "Stable per-connection identifier scoping the once-per-session \
                            static schema prefix (default: a single shared session). \
                            COGARCH-3525: keep stable across a job — rotating ids re-emits schema_prefix."
                    },
                    "cache": {
                        "type": "string",
                        "description": "Optional SQLite AST cache path"
                    },
                    "world_id": {
                        "type": "string",
                        "description": "WORLD-3302: stable world-session key scoping atlas/horizon/H(S) and the once-per-session schema prefix (may alias session_id). \
                            COGARCH-3525/LIVE-0004: must be non-empty when provided (blank → ok=false \
                            refuse_code=world_id_blank + recovery_hint); keep stable for the job."
                    },
                    "since": {
                        "type": "string",
                        "description": "WORLD-3302/3305: prior H(S) or turn cursor for roam|evolve (literal \"H(S)\" aliases the live digest)"
                    },
                    "H(S)": {
                        "type": "string",
                        "description": "WORLD-3302: Merkle / horizon digest the client last saw"
                    },
                    "focus": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "WORLD-3302/3303: source FILE paths / loci for roam, or from/to hints for travel|probe. \
                            COGARCH-3525/LIVE-0004: roam focus must be a source file path (not a directory); \
                            directories → ok=false refuse_code=roam_focus_not_file + recovery_hint. \
                            LIVE-0011: roam with no focus/path/paths → ok=false refuse_code=roam_focus_absent \
                            + recovery_hint (not opaque -32000). \
                            SYMBODOC-3808: docs tasks use focus docs:<corpus> or docs:verify (Hess); not a new mode."
                    },
                    "policy": {
                        "type": "string",
                        "enum": ["fast", "safe", "hunt"],
                        "description": "WORLD-3303: travel/probe path policy — fast (token+hop), safe (upweight risk), hunt (upweight low-σ via real σ(v|C))",
                        "default": "fast"
                    },
                    "from": {
                        "type": "string",
                        "description": "WORLD-3303/4013: travel/probe source continent id (or crates/... path / short alias), or a path::name symbol resolved by query_ast_node onto EXTRACTED (INFERRED after land) ASG edges. 0 or N>1 hits → AGENT-3718 named_miss comprehend, never a dangling hop."
                    },
                    "to": {
                        "type": "string",
                        "description": "WORLD-3303/4013: travel/probe destination continent id, or a path::name symbol (same resolution as `from`)"
                    },
                    "dest": {
                        "type": "string",
                        "description": "WORLD-3303: alias for `to`"
                    },
                    "k": {
                        "type": "integer",
                        "description": "WORLD-3303: probe corridor hop radius (default 1)",
                        "default": 1
                    },
                    "context": {
                        "type": "string",
                        "enum": ["explore", "security", "heal", "latency"],
                        "description": "WORLD-3304: quest context C for σ(v|C) tinting (default explore on land/roam/travel/probe; required for quest)"
                    },
                    "quest": {
                        "type": "string",
                        "enum": ["explore", "security", "heal", "latency"],
                        "description": "WORLD-3304: alias for `context`"
                    }
                },
                "required": []
            }),
        },
        McpTool {
            name: "list_promote_status".into(),
            description: "AUTONOMY-1506: query the durable closed-loop promote \
                status (branch, mode, rollback, main_untouched). Read-only."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "root": {
                        "type": "string",
                        "description": "Repository root used to resolve the default status path",
                        "default": "."
                    },
                    "status": {
                        "type": "string",
                        "description": "Optional promote-status JSON path \
                            (default: .symbotree/promote-status.json)"
                    }
                },
                "required": []
            }),
        },
        // CIOPS-2602: GitHub Actions management (ci-ops allowlist / cinf plane).
    ]
}

/// JSON-RPC / MCP initialize result payload.
///
/// CTXPACK-2001: `instructions` is a *generated* delivery channel for the
/// packed-context discipline (see [`crate::delivery`]), not a hand-written
/// summary. Gemini CLI appends this string to its system prompt
/// unconditionally, so for that client it is the only automatic channel — the
/// `.cursor/rules/*.mdc` file Cursor reads does not travel. It is billed by the
/// session-accounting harness alongside every other channel.
pub fn initialize_result() -> Value {
    json!({
        "protocolVersion": MCP_PROTOCOL_VERSION,
        "capabilities": {
            "tools": { "listChanged": false }
        },
        "serverInfo": {
            "name": "symbotreed",
            "version": env!("CARGO_PKG_VERSION")
        },
        "instructions": crate::delivery::mcp_instructions()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_includes_required_tools() {
        let names: Vec<_> = mcp_tools().into_iter().map(|t| t.name).collect();
        assert_eq!(names.len(), 17, "mcp_tools_new must stay 0");
        assert!(names.contains(&"execute_ast_surgery".into()));
        assert!(names.contains(&"query_ast_node".into()));
        assert!(names.contains(&"run_sast_scan".into()));
        assert!(names.contains(&"attach_bpftime_probes".into()));
        assert!(names.contains(&"list_probe_targets".into()));
        assert!(names.contains(&"detach_bpftime_probes".into()));
        assert!(names.contains(&"trace_object_staleness".into()));
        assert!(names.contains(&"list_stale_objects".into()));
        assert!(names.contains(&"inject_usdt_markers".into()));
        assert!(names.contains(&"attach_usdt_probes".into()));
        assert!(names.contains(&"drain_probe_telemetry".into()));
        assert!(names.contains(&"list_telemetry_events".into()));
        assert!(names.contains(&"list_heal_queue".into()));
        assert!(names.contains(&"ingest_heal_queue".into()));
        assert!(names.contains(&"run_closed_loop".into()));
        assert!(names.contains(&"list_promote_status".into()));
        assert!(names.contains(&"pack_context".into()));
    }

    #[test]
    fn pack_context_schema_documents_comprehend_and_edit_contract() {
        let tool = mcp_tools()
            .into_iter()
            .find(|t| t.name == "pack_context")
            .expect("pack_context tool present");
        assert!(tool.description.contains("comprehend"));
        assert!(tool.description.contains("edit"));
        assert!(tool.description.contains("land"));
        assert!(tool.description.contains("roam"));
        assert!(tool.description.contains("travel"));
        assert!(tool.description.contains("probe"));
        assert!(tool.description.contains("quest"));
        assert!(tool.description.contains("evolve"));
        assert!(tool.description.contains("edge_delta"));
        assert!(
            tool.description.contains("community_id") || tool.description.contains("god_degree")
        );
        assert!(!tool.description.contains("god_nodes"));
        assert!(!mcp_tools().iter().any(|t| t.name == "god_nodes"));
        assert!(tool.description.contains("merge") || tool.description.contains("COGARCH-3512"));
        assert!(tool.description.contains("sticky") || tool.description.contains("COGARCH-3513"));
        assert!(
            tool.description.contains("COGARCH-3514")
                || tool.description.contains("E∞")
                || tool.description.contains("Cov soak")
        );
        assert!(
            tool.description.contains("COGARCH-3515") || tool.description.contains("plasticity")
        );
        assert!(
            tool.description.contains("COGARCH-3516")
                || tool.description.contains("tint_applied")
                || tool.description.contains("ontology σ tint")
        );
        assert!(
            tool.description.contains("COGARCH-3517")
                || tool.description.contains("durable plastic")
                || tool.description.contains("promote_ready")
        );
        assert!(
            tool.description.contains("COGARCH-3518")
                || tool.description.contains("COGARCH-3519")
                || tool.description.contains("COGARCH-3520")
                || tool.description.contains("COGARCH-3521")
                || tool.description.contains("plastic sync")
                || tool.description.contains("plane_split_rpc")
                || tool.description.contains("session_fs_rpc")
                || tool.description.contains("e4_fs_stitch")
                || tool.description.contains("sync_applied")
        );
        assert!(
            tool.description.contains("COGARCH-3525")
                || tool.description.contains("budget_tokens>=3600"),
            "pack_context must document the COGARCH-3525 agent tool-use standard"
        );
        assert!(tool.description.contains("H_node"));
        assert!(tool.description.contains("clamped"));
        assert!(
            tool.description.contains("OPT-platform-pack-clamp")
                || tool.description.contains("recovery_hint"),
            "pack_context must document OPT-platform-pack-clamp clamp recovery_hint"
        );
        assert!(
            tool.description.contains("HEAL-refuse-clamp-passthrough")
                || tool.description.contains("refuse_code"),
            "pack_context must document HEAL-refuse-clamp-passthrough for structured refuses"
        );
        let props = tool.input_schema["properties"]
            .as_object()
            .expect("object schema");
        let budget_desc = props["budget_tokens"]["description"].as_str().unwrap();
        assert!(
            budget_desc.contains("3600"),
            "budget_tokens schema must advertise the land floor"
        );
        let focus_desc = props["focus"]["description"].as_str().unwrap();
        assert!(
            focus_desc.to_ascii_lowercase().contains("file"),
            "focus schema must say roam focus is a source file"
        );
        for field in [
            "paths",
            "path",
            "hash",
            "node_id",
            "content_hash",
            "mode",
            "threshold",
            "depth",
            "budget_tokens",
            "world_id",
            "since",
            "H(S)",
            "focus",
            "policy",
            "from",
            "to",
            "dest",
            "k",
            "context",
            "quest",
        ] {
            assert!(props.contains_key(field), "missing schema field {field}");
        }
        let modes = tool.input_schema["properties"]["mode"]["enum"]
            .as_array()
            .expect("mode enum");
        assert_eq!(
            modes.len(),
            9,
            "mcp_tools_new=0: do not add a docs mode enum"
        );
        for mode in [
            "comprehend",
            "edit",
            "land",
            "roam",
            "travel",
            "probe",
            "quest",
            "evolve",
            "merge",
        ] {
            assert!(
                modes.iter().any(|v| v.as_str() == Some(mode)),
                "mode enum missing {mode}"
            );
        }
        // CTXPACK-1803: the schema itself must advertise the disambiguation
        // contract, since the tool schema is what the client model reads.
        assert!(tool.description.contains("node_id"));
        assert!(tool.description.contains("hash_match_count"));
    }

    /// CTXPACK-2001: the `instructions` channel a non-rules client receives is
    /// generated from the canonical rules file, carries every rule id, and
    /// still states the server facts a bare client needs.
    #[test]
    fn initialize_instructions_deliver_the_generated_rules() {
        let result = initialize_result();
        let instructions = result["instructions"]
            .as_str()
            .expect("instructions is a string");
        assert_eq!(instructions, crate::delivery::mcp_instructions());
        for id in crate::delivery::rule_ids() {
            assert!(
                instructions.contains(&id),
                "instructions channel omits rule {id}"
            );
        }
        assert!(instructions.contains("pack_context"));
        assert!(instructions.contains("Bearer token"));
        assert!(instructions.contains("clamped: true"));
        assert_eq!(result["protocolVersion"], MCP_PROTOCOL_VERSION);
    }

    /// KERNEL-4202: apply/surgery schema is pathless (node_id/hash only).
    #[test]
    fn kernel_4202_execute_ast_surgery_schema_has_no_path() {
        let tool = mcp_tools()
            .into_iter()
            .find(|t| t.name == "execute_ast_surgery")
            .expect("execute_ast_surgery");
        let props = tool.input_schema["properties"]
            .as_object()
            .expect("object schema");
        assert!(
            !props.contains_key("path"),
            "KERNEL-4202: MCP apply must not advertise path: {props:?}"
        );
        assert!(
            !props.contains_key("paths"),
            "KERNEL-4202: MCP apply must not advertise paths: {props:?}"
        );
        assert!(props.contains_key("node_id"), "node_id required in schema");
        assert!(props.contains_key("hash"), "hash required in schema");
        let required = tool.input_schema["required"]
            .as_array()
            .expect("required array");
        assert!(
            !required.iter().any(|v| v.as_str() == Some("path")),
            "path must not be required"
        );
        assert!(tool.description.contains("KERNEL-4202"));
        assert!(tool.description.contains("apply_path_forbidden"));
        assert!(tool.description.contains("node_id"));
    }
}
