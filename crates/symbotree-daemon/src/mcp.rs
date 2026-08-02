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
                O(1) rollback."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Source file path to surgically rewrite"
                    },
                    "intent_json": {
                        "type": "string",
                        "description": "SurgeryIntent JSON (object, array, or file path). \
                            When omitted, constructs RawSQLExecution → parameterized_query."
                    },
                    "target_name": {
                        "type": "string",
                        "description": "Named AST subtree when intent_json is omitted",
                        "default": "RawSQLExecution"
                    },
                    "replacement_kind": {
                        "type": "string",
                        "description": "replacement_kind for constructed Replace intents",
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
                    "cache": {
                        "type": "string",
                        "description": "Optional SQLite AST cache path"
                    }
                },
                "required": ["path"]
            }),
        },
        McpTool {
            name: "query_ast_node".into(),
            description: "Parse a source file, persist H_node hashes into the \
                SQLite AST cache, and query a node by structural hash, node id, \
                or display name. Maps to `symbotree hash` / CACHE-201 lookups."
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
                        "description": "Named subtree identifier (function / type name)"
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
                `symbotree scan`."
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
                cache. Never performs full-binary instrumentation."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "binary": {
                        "type": "string",
                        "description": "Compiled binary path to instrument"
                    },
                    "sources": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Source files whose high-risk AST nodes become probe targets"
                    },
                    "path": {
                        "type": "string",
                        "description": "Single source file (alias for sources=[path])"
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
                zero structural logic and provide static attach anchors."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "JIT source file (Java / JavaScript)"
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
                memory addresses so GC/JIT address shifts cannot break linkage."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "JIT source file (Java / JavaScript)"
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
            description: "INSTRUMENT-604: asynchronously drain the lock-free eBPF \
                ring buffer of Stage 4 Z3 failures and staleness / H_node failure \
                traces for offline post-mortem analysis. Never blocks probe emit \
                paths."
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
            description: "AUTONOMY-1504: ingest soak/CI/SAST/telemetry/test \
                failure artifacts into the durable self-heal queue. Optionally \
                inject the known-bug fixture. Does not mutate source; queue \
                JSON only."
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
        McpTool {
            name: "pack_context".into(),
            description: "CTXPACK-1801: read-only context packing for LLM \
                sessions. mode=comprehend (default) returns a STREAM-301..304 \
                thresholded symbol stream (op[+name] lines; hashes/token text \
                excluded) plus metrics {raw_tokens, stream_tokens, \
                reduction_ratio, context_loss:false}. mode=edit requires \
                exactly one H_node hash and one path; returns verbatim masked \
                bytes for that subtree only + packed neighborhood (refuses \
                multi-file / whole-file dumps). Secret masking applied before \
                egress. Static STREAM schema prefix emitted once per session. \
                All tool replies (including this one) are clamped at the \
                dispatch point to budget_tokens (default 8192 \
                approx_cl100k tokens; override via budget_tokens or \
                SYMBOTREE_RESPONSE_BUDGET_TOKENS)."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "paths": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Source file paths to pack (comprehend)"
                    },
                    "path": {
                        "type": "string",
                        "description": "Single source path (alias / required for edit)"
                    },
                    "hash": {
                        "type": "string",
                        "description": "H_node hex digest (required for edit mode)"
                    },
                    "mode": {
                        "type": "string",
                        "description": "comprehend (default) | edit",
                        "default": "comprehend"
                    },
                    "threshold": {
                        "type": "number",
                        "description": "PageRank threshold percentile (STREAM-302/304)",
                        "default": 80.0
                    },
                    "depth": {
                        "type": "integer",
                        "description": "Optional max symbol depth for stream / neighborhood"
                    },
                    "budget_tokens": {
                        "type": "integer",
                        "description": "Per-call response budget override (default 8192)",
                        "default": 8192
                    },
                    "cache": {
                        "type": "string",
                        "description": "Optional SQLite AST cache path"
                    }
                },
                "required": []
            }),
        },
    ]
}

/// JSON-RPC / MCP initialize result payload.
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
        "instructions": "Symbotree MCP daemon. Authenticate with Bearer token. \
            Tools: execute_ast_surgery, query_ast_node, run_sast_scan, \
            attach_bpftime_probes, list_probe_targets, detach_bpftime_probes, \
            trace_object_staleness, list_stale_objects, \
            inject_usdt_markers, attach_usdt_probes, \
            drain_probe_telemetry, list_telemetry_events, \
            list_heal_queue, ingest_heal_queue, \
            run_closed_loop, list_promote_status, pack_context. \
            Response budget default: 8192 approx_cl100k tokens \
            (SYMBOTREE_RESPONSE_BUDGET_TOKENS / pack_context.budget_tokens)."
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_includes_required_tools() {
        let names: Vec<_> = mcp_tools().into_iter().map(|t| t.name).collect();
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
}
