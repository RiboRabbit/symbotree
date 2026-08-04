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
//! - `pack_context` (comprehend/edit modes over STREAM-301..304 +
//!   CACHE-201..204, with a response budget clamp applied at the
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
            description: "AUTONOMY-1504 / MCPOPS-3001: ingest soak/CI/local-CI/\
                SAST/telemetry/test failure artifacts into the durable self-heal \
                queue. Pass local_ci_run_id to bridge a failed run_local_ci run. \
                Optionally inject the known-bug fixture. Does not mutate source; \
                queue JSON only."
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
                    "local_ci_report": {
                        "type": "string",
                        "description": "Path to local CI failure report JSON (MCPOPS-3001)"
                    },
                    "local_ci_run_id": {
                        "type": "string",
                        "description": "Failed local CI run_id from list_local_ci_runs (MCPOPS-3001)"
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
                CACHE-203 secret masking is \
                applied before any packed payload leaves the daemon. The \
                static STREAM-304 schema prefix is emitted once per session \
                (first pack reply) and referenced by id afterwards. Never \
                mutates source. All tool replies (including this one) are \
                subject to the platform.rs response budget clamp; oversized \
                replies come back truncated with `clamped: true`."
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
                        "enum": ["comprehend", "edit"],
                        "description": "comprehend: thresholded symbol stream (default). \
                            edit: verbatim bytes for exactly one H_node subtree.",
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
                            dispatch-point clamp (default: daemon-wide response budget)"
                    },
                    "session_id": {
                        "type": "string",
                        "description": "Stable per-connection identifier scoping the once-per-session \
                            static schema prefix (default: a single shared session)"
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
        McpTool {
            name: "dispatch_workflow".into(),
            description: "CIOPS-2602: workflow_dispatch on an allowlisted \
                owner/name. Requires SYMBOTREE_GITHUB_TOKEN (+ repo allowlist)."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "repo": {
                        "type": "string",
                        "description": "Target owner/name (must be allowlisted)"
                    },
                    "workflow": {
                        "type": "string",
                        "description": "Workflow file name or numeric id (e.g. n1.yml)"
                    },
                    "ref": {
                        "type": "string",
                        "description": "Git ref to run against (default main)"
                    },
                    "inputs": {
                        "type": "object",
                        "description": "Optional workflow_dispatch inputs object"
                    }
                },
                "required": ["repo", "workflow"]
            }),
        },
        McpTool {
            name: "list_workflow_runs".into(),
            description: "CIOPS-2602: list recent Actions runs for an allowlisted repo \
                (optionally filtered by workflow file/id)."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "repo": { "type": "string" },
                    "workflow": {
                        "type": "string",
                        "description": "Optional workflow file name or id"
                    },
                    "per_page": {
                        "type": "integer",
                        "description": "Page size 1..=100 (default 10)"
                    },
                    "status": {
                        "type": "string",
                        "description": "Optional GitHub run status filter"
                    },
                    "branch": {
                        "type": "string",
                        "description": "Optional branch filter"
                    }
                },
                "required": ["repo"]
            }),
        },
        McpTool {
            name: "get_workflow_run".into(),
            description: "CIOPS-2602: fetch one Actions run by id on an allowlisted repo.".into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "repo": { "type": "string" },
                    "run_id": {
                        "type": "integer",
                        "description": "GitHub Actions run id"
                    }
                },
                "required": ["repo", "run_id"]
            }),
        },
        McpTool {
            name: "get_workflow_logs".into(),
            description: "CIOPS-2602: jobs summary + bounded redacted log excerpt \
                for one run on an allowlisted repo."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "repo": { "type": "string" },
                    "run_id": { "type": "integer" },
                    "max_chars": {
                        "type": "integer",
                        "description": "Max log excerpt chars (default 24000, clamp 1000..=100000)"
                    }
                },
                "required": ["repo", "run_id"]
            }),
        },
        McpTool {
            name: "cancel_workflow_run".into(),
            description: "CIOPS-2602: cancel an in-progress Actions run on an allowlisted repo."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "repo": { "type": "string" },
                    "run_id": { "type": "integer" }
                },
                "required": ["repo", "run_id"]
            }),
        },
        // CIOPS-2704: capacity-aware local CI on the cinf instance (act).
        McpTool {
            name: "run_local_ci".into(),
            description: "CIOPS-2704: start a local act CI run on this instance for an \
                allowlisted owner/name at ref (main or branch). Capacity-gated."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "repo": {
                        "type": "string",
                        "description": "Target owner/name (must be allowlisted)"
                    },
                    "ref": {
                        "type": "string",
                        "description": "Git ref (default main)"
                    },
                    "workflow": {
                        "type": "string",
                        "description": "Workflow path relative to checkout (e.g. .github/workflows/ci.yml)"
                    },
                    "inputs": {
                        "type": "object",
                        "description": "Optional act --input key=value map"
                    }
                },
                "required": ["repo", "workflow"]
            }),
        },
        McpTool {
            name: "list_local_ci_runs".into(),
            description: "CIOPS-2704: list recent local CI runs on this instance.".into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "repo": { "type": "string" },
                    "status": { "type": "string" },
                    "per_page": { "type": "integer" }
                },
                "required": []
            }),
        },
        McpTool {
            name: "get_local_ci_run".into(),
            description: "CIOPS-2704: status/conclusion for one local CI run.".into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "run_id": { "type": "string" }
                },
                "required": ["run_id"]
            }),
        },
        McpTool {
            name: "get_local_ci_logs".into(),
            description: "CIOPS-2704: bounded redacted log excerpt for a local CI run.".into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "run_id": { "type": "string" },
                    "max_chars": { "type": "integer" }
                },
                "required": ["run_id"]
            }),
        },
        McpTool {
            name: "cancel_local_ci_run".into(),
            description: "CIOPS-2704: cancel an in-progress local CI run.".into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "run_id": { "type": "string" }
                },
                "required": ["run_id"]
            }),
        },
        McpTool {
            name: "get_local_ci_capacity".into(),
            description: "CIOPS-2704: host capacity snapshot (raw, max_concurrent, active).".into(),
            input_schema: json!({
                "type": "object",
                "properties": {},
                "required": []
            }),
        },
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
        assert!(names.contains(&"dispatch_workflow".into()));
        assert!(names.contains(&"list_workflow_runs".into()));
        assert!(names.contains(&"get_workflow_run".into()));
        assert!(names.contains(&"get_workflow_logs".into()));
        assert!(names.contains(&"cancel_workflow_run".into()));
        assert!(names.contains(&"run_local_ci".into()));
        assert!(names.contains(&"list_local_ci_runs".into()));
        assert!(names.contains(&"get_local_ci_run".into()));
        assert!(names.contains(&"get_local_ci_logs".into()));
        assert!(names.contains(&"cancel_local_ci_run".into()));
        assert!(names.contains(&"get_local_ci_capacity".into()));
    }

    #[test]
    fn pack_context_schema_documents_comprehend_and_edit_contract() {
        let tool = mcp_tools()
            .into_iter()
            .find(|t| t.name == "pack_context")
            .expect("pack_context tool present");
        assert!(tool.description.contains("comprehend"));
        assert!(tool.description.contains("edit"));
        assert!(tool.description.contains("H_node"));
        assert!(tool.description.contains("clamped"));
        let props = tool.input_schema["properties"]
            .as_object()
            .expect("object schema");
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
        ] {
            assert!(props.contains_key(field), "missing schema field {field}");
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
}
