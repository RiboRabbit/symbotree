"""Deterministic ticket planners (LLM-optional)."""

from __future__ import annotations

from typing import Any

from symbotree_orchestrator.catalog import Ticket

IMPLEMENTATION_HINTS: dict[str, list[str]] = {
    "SETUP-001": [
        "Ensure .devcontainer/{Dockerfile,docker-compose.yml,devcontainer.json} exist",
        "Verify rustc/python3/clang in container via scripts/smoke_compile.sh",
    ],
    "SETUP-004": [
        "Init third_party/bpftime submodule (or let scripts/bootstrap_bpftime.sh clone)",
        "Run SYMBOTREE_BOOTSTRAP_BPFTIME=1 bash scripts/bootstrap.sh (Dev Container postCreate)",
        "Confirm ~/.bpftime on PATH and `bpftime --help` resolves load/attach",
        "make -C samples/bpftime all && bash scripts/verify_bpftime_env.sh (attach dry-run OK)",
        "Fan cli_help / mock_malloc / attach checks via async LangGraph bpftime_env node",
    ],
    "PARSER-101": [
        "Keep maintained Tree-sitter grammars for Python/C++/Go/Kotlin/Java/Rust/XML/SQL (+ JS)",
        "Unified parse API: source + language id → JSON AST with byte offsets and line/column",
        "Ensure samples/hello/corpus has ≥10 fixtures per target language",
        "Fan corpus parses via LangGraph dispatch_parse / dispatch_polyglot_corpus",
    ],
    "PARSER-102": [
        "Treat C/C++ preprocessor directives via extras / #MACRO bounds",
        "Ensure macro-heavy headers do not emit ERROR roots",
    ],
    "PARSER-103": [
        "Build a dedicated tokio multi-thread runtime as a native CPU worker pool",
        "Offload parse_file/parse_source jobs via spawn_blocking across configurable threads",
        "Expose thread sizing via SYMBOTREE_PARSER_THREADS env and symbotree parse-batch --threads",
        "Dispatch parse batches from the LangGraph orchestrator asynchronously without blocking the graph",
    ],
    "CACHE-201": [
        "Extend Merkle mapping with recursive CTEs for subtree queries",
        "Benchmark 10k-node insert/retrieve < 50ms",
    ],
    "CACHE-202": [
        "Hash nodes from kind + ordered child hashes only, excluding offsets and comments",
        "Persist H_node and the content hash in nodes/files, migrating older schemas in place",
        "Diff a fresh parse against the cached tree, reporting only subtrees where the hash moved",
        "Scan fixture batches from the LangGraph orchestrator via concurrent symbotree diff runs",
    ],
    "CACHE-204": [
        "Give each agent workflow a private in-memory replica of the master SQLite AST cache",
        "CAS-merge modified subtrees on content hash; reject with expected vs actual on conflict",
        "Serialize master commits on one writer mutex so SQLITE_BUSY/LOCKED never reach callers",
        "Fan the mvcc_concurrency suite from the LangGraph orchestrator via async cargo-test nodes",
    ],
    "PARSER-104": [
        "Elevate per-language ASTs into a unified Abstract Semantic Graph (ASG)",
        "Store cross-language FFI/import/shared-memory links in edges.edge_type (never ast_child)",
        "Map Symbol Go(@Handler) -> Symbol C++(@MemoryPointer) for the samples/asg fixture pair",
        "Fan ASG fixture groups from the LangGraph orchestrator via async symbotree asg nodes",
    ],
    "STREAM-301": [
        "Flatten SQLite AST into symbol stream without punctuation noise",
        "Emit structural intent markers for ENGINE-401",
    ],
    "STREAM-302": [
        "PageRank-score STREAM-301 symbols over AST/ASG structural edges",
        "Threshold by percentile before LLM handoff; keep stream --rank working",
    ],
    "STREAM-303": [
        "Exempt Semantic Anchors (ASG / alloc / risk) from percentile truncation",
        "Retain anchors at 99% threshold while still dropping boilerplate",
    ],
    "STREAM-304": [
        "Benchmark raw vs thresholded-stream token counts across 10 enterprise fixtures",
        "Measure offline-safe TTFT / prefill acceleration on the ENGINE-401 local path",
        "Track static-prefix prompt-cache utilization (≥90%) without context-loss errors",
        "Fan suite checks from LangGraph via async symbotree stream --benchmark nodes",
    ],
    "ENGINE-401": [
        "Ingest STREAM-302/303 thresholded RankedSymbolStream; emit SurgeryIntent only",
        "Route Local vs Cloud LLMs from dynamic capability requirements (mockable offline)",
        "Run compact symbolic attention + PagedAttention KV pages under the 24GiB VRAM ceiling",
        "Fan intent fixtures from the LangGraph orchestrator via async symbotree intent nodes",
    ],
    "ENGINE-402": [
        "Validate SurgeryIntent with a Z3-compatible SMT backend on CPU threads",
        "Enforce OrderExecution => RiskCheckPassed Boolean control-flow boundary",
        "Reject malformed LLM intents that excise pre-trade risk_check; block decoder admission",
        "Fan accept+reject fixtures from the LangGraph orchestrator via async smt_gatekeep nodes",
    ],
    "ENGINE-404": [
        "Enforce Outlines/Guidance-style constrained decoding on SurgeryIntent generation",
        "Apply logit masking so invalid structural tokens have absolute zero probability",
        "Stress at T=1.5: 100% schema-compliant abstract commands, no Markdown/raw syntax",
        "Fan high-temperature fixtures from the LangGraph orchestrator via async constrained_decode nodes",
    ],
    "DECODER-501": [
        "Parse Protocol Buffer–shaped SurgeryIntent (Excise/Inject/Replace @ NodeHash)",
        "Localize targets via AstCache H_node queries; splice AST in-memory",
        "Local codegen bypasses the LLM; assert gcc/javac accepts rewritten source",
        "Fan RawSQLExecution→parameterized_query fixtures via async ast_surgery nodes",
    ],
    "DECODER-502": [
        "Map excised-node byte-range + line/column offsets; splice only that span",
        "Interpolate injected nodes into the original text buffer without sibling reformatting",
        "Assert irregular tabs/spaces/block comments outside the target span stay byte-identical",
        "Fan poorly-formatted legacy fixtures via async fidelity_surgery LangGraph nodes",
    ],
    "DECODER-503": [
        "Treat the AST as a DAG during patching; topo-sort before excision",
        "Acquire leaf (child) locks before parent structural nodes; queue/reject out-of-sequence parents",
        "Same-ms parent-delete + child-parameter race must not corrupt the tree",
        "Fan concurrent race fixtures via async dag_lock LangGraph nodes",
    ],
    "DECODER-504": [
        "Begin an in-memory workspace transaction pinning H_cached AST Arc pointers",
        "On Stage 4 Deny (Z3 timeout / Cascading Constraint Fallback) abort with O(1) pointer reset",
        "Never write corrupted / partial edits to durable disk or the SQLite cache",
        "Fan Stage-4-Deny rollback fixtures via async ast_rollback LangGraph nodes",
    ],
    "CLI-1102": [
        "Expose MCP/gRPC daemon (symbotreed) over UNIX socket",
        "Tools: execute_ast_surgery, query_ast_node, run_sast_scan",
    ],
    "INSTRUMENT-601": [
        "Embed bpftime userspace probe engine into symbotreed (ProbeManager)",
        "Attach probes only to high-risk AST hashes (alloc / DB / crypto)",
        "Build IP→H_node map linking binary VAs back to SQLite cache hashes",
        "Benchmark selective bpftime vs baseline vs kernel uprobe model; assert insignificant degradation",
        "Fan attach + overhead checks via async LangGraph bpftime_probe nodes",
    ],
    "INSTRUMENT-603": [
        "Identify high-risk AST nodes in JIT/GC languages (Java / Node.js)",
        "Inject USDT NOP markers into those nodes prior to local compilation (zero logic change)",
        "Attach bpftime probes to static USDT markers rather than shifting physical addresses",
        "Assert continuous attachment across high-frequency GC pauses",
        "Fan inject + GC-stability checks via async LangGraph usdt_jit_probe nodes",
    ],
    "INSTRUMENT-604": [
        "Implement lock-free eBPF ring buffer for all outgoing probe telemetry",
        "Route Stage 4 Z3 failures and INSTRUMENT-602 staleness traces into the async queue",
        "Ensure zero lock contention against CPU parsing / GPU reasoning threads",
        "Stress 100k simulated leaks/sec; assert async capture + unaffected host latency",
        "Fan concurrent ring stress / drain checks via async LangGraph ring_buffer_telemetry nodes",
    ],
    "OBS-1301": [
        "Integrate tracing + tracing-opentelemetry across parse → cache → SMT → decode",
        "Span ast_parse_time, sqlite_hash_time, z3_proof_time, surgery_decode_time",
        "Emit structured JSON spans (µs) for SYMBOTREE_LOG=json; OTLP when SYMBOTREE_LOG=trace",
        "Preserve parent-child span relationships CLI → Parser → SQLite → Decoder",
        "Fan concurrent parse-and-patch tracing checks via async LangGraph otel_profiling nodes",
    ],
    "QUANT-903": [
        "Validate generated C++ execution-module ASTs with ENGINE-402/403 Z3/OfflineSmt BMC",
        "Enforce P(OrderExecution)|P(RiskCheckPassed)=1; reject exception-branch risk bypasses",
        "Block module generation (no execution_modules row) when SMT verdict is Rejected",
        "Fan accept+reject fixtures via async LangGraph quant_risk_gate nodes",
    ],
    "QUANT-904": [
        "Attach bpftime userspace probes to QUANT-902/903 risk_check and order_execute AST nodes",
        "Measure TTFT-equivalent signal→order latency without measurable system overhead",
        "Map latency spikes strictly to static H_node hashes; feed additive PGO hook",
        "Fan probe-attach / HF-sim / H_node checks via async LangGraph quant_latency_profile nodes",
    ],
    "BOOTSTRAP-701": [
        "Ingest the active Symbotree Rust/C++ repository via the standard parse pipeline",
        "Materialize an internal SQLite AST node graph whose H_node matches physical structure",
        "Assert zero ERROR/MISSING nodes and map every internal function + memory pointer",
        "Run scripts/host_parse_parity.sh (raw line/function counts vs AST) via async LangGraph host_parse nodes",
    ],
    "BOOTSTRAP-702": [
        "Consume QUANT-904 PgoLatencyHook / eBPF latency samples as the PGO signal",
        "Feed parser/cache bottlenecks to the Neuro-Symbolic Engine; score rewrites on a Pareto frontier (latency vs KV-cache VRAM)",
        "Execute rewrites in an isolated Shadow Graph; halt safely when H_current = H_cached",
        "Fan bottleneck-detect / shadow-rewrite / Pareto checks via async LangGraph self_optimize nodes",
    ],
    "BOOTSTRAP-703": [
        "Configure Local AST Surgery Decoder to emit compiled binary targets for parser / symbolic encoder / AST surgical patcher",
        "Hot-swap the running process onto newly compiled self-hosted binaries (atomic rename + optional execve)",
        "Operate independently of the Stage 0 host compiler after activation; preserve deterministic execution parity",
        "Fan self-host build / hot-swap / e2e multi-pass checks via async LangGraph self_host nodes",
    ],
    "CI-1004": [
        "Complete .github/workflows/release.yml on semver tags (vX.Y.Z / v0.0.1-rc1) for Stage 3 self-hosted releases",
        "Compile Linux x86_64 + ARM64 binaries; package archives with SHA-256; publish via softprops/action-gh-release",
        "Build/push production Docker runtime images to ghcr.io with :latest and :vX.Y.Z; keep private-repo pull permissions",
        "Fan release-build / checksum / image-tag checks via async LangGraph release_artifacts nodes",
    ],
    "AUTONOMY-1501": [
        "Add a GitHub Actions soak-deploy workflow reusing CI-1004 GHCR / package surfaces for symbotree + symbotreed",
        "Run a seamless soak window (default 5h; short smoke override for CI) with health probes and crash restart",
        "Emit durable soak telemetry/artifacts (logs, restart count, exit reason) compatible with OBS/INSTRUMENT",
        "Fan soak workflow schema + smoke checks via an async LangGraph node without blocking the event loop",
    ],
    "AUTONOMY-1502": [
        "Expose CLI-1102 MCP beyond local UNIX socket as an authenticated Cursor-reachable remote gateway",
        "Ship Cursor MCP config + token auth + least-privilege tool allowlist against the soak deployment",
        "Prove tools/list + query_ast_node (read-only) from a remote client; reject unauthenticated access",
    ],
    "AUTONOMY-1503": [
        "Component-wise architect analysis of first-party crates via host-parse / ASG / SAST / benchmarks",
        "Emit machine-readable capability + risk inventory with H_node / path links (analysis only)",
        "Fan crate coverage + inventory emit via async LangGraph architect_inventory without blocking the event loop",
        "Missing-crate detection fails the ticket; fixture subset yields stable inventory JSON",
    ],
    "AUTONOMY-1504": [
        "Aggregate soak/CI/SAST/telemetry/test failures into a durable self-heal queue (bugs first-class)",
        "Classify bug_fix vs performance_optimize vs architectural_debt with repro + owning component",
        "Inject known-bug fixture → enqueue; query via MCP list_heal_queue; benign noise must not duplicate",
        "Fan inject/ingest/dedupe/MCP list via async LangGraph heal_queue without blocking the event loop",
    ],
    "AUTONOMY-1505": [
        "Run ENGINE→Z3/BMC→DECODER surgery on own source per heal-queue item under Shadow Graph",
        "Cover bugs + micro-opts; DECODER-504 O(1) rollback on Stage-4 deny; no ungated main mutation",
        "Heal poisoned fixture with fidelity; opt yields measurable improvement or H_current=H_cached halt",
        "Fan bug-heal / micro-opt / Stage-4 rollback via async LangGraph self_heal without blocking the event loop",
    ],
    "AUTONOMY-1506": [
        "Wire Cursor via remote MCP (run_closed_loop / list_promote_status) to drive analyze→queue→heal against the live soak deployment",
        "Promote only via branch/PR/CI (fmt/clippy/test/SAST); block merge on regression; optional OVERSEER compliance hooks",
        "Dress-rehearsal: dry-run plan-only; apply sandbox PR artifacts without force-pushing main; rollback on regression",
        "Fan analyze/queue/heal/verify/promote via async LangGraph closed_loop without blocking the event loop",
    ],
    "CLOUD-1601": [
        "Author ADR for hosted MCP: GHCR primary + optional Docker Hub private mirror + Cloud Run edge topology",
        "Document free-tier constraints, threat model, edge allowlist, and secret-handling (no PATs in git/chat)",
        "Keep AUTONOMY-1501 soak on Actions; Cloud Run is Cursor-facing MCP only",
        "Fan ADR presence / required-section / secret-hygiene checks via async LangGraph hosted_mcp without blocking the event loop",
    ],
    "CLOUD-1602": [
        "Optionally mirror release images to Docker Hub private repo via Actions secrets (never interactive docker login)",
        "Keep GHCR as primary; Hub failure must not break release; dry-run validates tags/names",
        "Document optional Hub mirror under docs/project-files/06-cloud-hosted/ aligned with CLOUD-1601 ADR",
        "Fan Hub workflow schema / tag-name / secret-hygiene checks via async LangGraph multi_registry without blocking the event loop",
    ],
    "CLOUD-1603": [
        "Package symbotreed Cloud Run entrypoint on 0.0.0.0:$PORT with /health + token-gated /mcp/tools+/rpc",
        "Ship gcloud/Terraform service skeleton with free-tier knobs (min-instances=0, concurrency, timeout)",
        "Prefer GHCR image pull; document under docs/project-files/06-cloud-hosted/ aligned with CLOUD-1601 ADR",
        "Fan entrypoint/$PORT/health + Terraform/gcloud skeleton checks via async LangGraph cloud_run_service without blocking the event loop",
    ],
    "CLOUD-1604": [
        "Wire Secret Manager / env MCP token injection and hosted edge allowlist denying mutators",
        "Document token rotation; keep closed-loop apply off the public edge until explicitly approved",
        "Ship autonomy-edge preset (query/SAST/list_* only; deny surgery/probes/USDT/closed-loop apply with -32003)",
        "Fan autonomy-edge / Secret Manager wiring / rotation-runbook / secret-hygiene checks via async LangGraph secrets_edge without blocking the event loop",
    ],
    "CLOUD-1605": [
        "Ship Cursor HTTPS MCP config + harden stdio bridge for TLS / 401 / cold-start retries",
        "Provide local smoke against staged Cloud Run URL (reuse AUTONOMY-1502 bridge patterns)",
        "Document under docs/project-files/06-cloud-hosted/ aligned with CLOUD-1601 ADR D2/D4/D7",
        "Fan HTTPS MCP config / bridge retry-TLS / secret-hygiene checks via async LangGraph cursor_https_pack without blocking the event loop",
    ],
    "CLOUD-1606": [
        "Live dress rehearsal: tools/list + query_ast_node + run_sast_scan against Cloud Run",
        "Ops runbook: cold-start expectations, free-tier budget/credit headroom, disable/rollback previous revision",
        "Ship operator-gated live smoke + structural --dry-run when SYMBOTREE_REMOTE_URL/SYMBOTREE_RPC_TOKEN absent",
        "Keep short hosted smoke distinct from AUTONOMY-1501 5h soak; no plaintext tokens in git",
        "Fan runbook / smoke-contract / fixture / validate checks via async LangGraph live_dress_rehearsal without blocking the event loop",
    ],
    "SELFOPT-1701": [
        "Stand up private Cursor MCP control plane (soak/GCE/tunnel) with autonomy; operator-gated all only",
        "Configure Cursor Web Command stdio MCP bridge with SPLIT args (--url separate); token via env only",
        "Document token handling and tools/list smoke vs edge denylist (ingest_heal_queue + run_closed_loop private-only)",
        "Ship structural --dry-run / validate when private host absent; optional live smoke via SYMBOTREE_REMOTE_URL",
        "Never set SYMBOTREE_ALLOW_TOOLS=all on public Cloud Run; keep autonomy-edge invariants",
        "Fan private-plane docs / stdio-split / allowlist / validate checks via async LangGraph private_mcp_plane without blocking the event loop",
    ],
    "SELFOPT-1702": [
        "Mount repo + heal/bootstrap fixtures on private plane for real MCP paths",
        "Prove query_ast_node / run_sast_scan on heal fixture and at least one crate path",
        "Document GCE / local / soak mount layout; keep public Cloud Run slim (hello.py only)",
        "Ship structural --dry-run / validate when private host absent; optional live via SYMBOTREE_REMOTE_URL",
        "Fan mount docs / fixture presence / path contracts / validate checks via async LangGraph source_mount without blocking the event loop",
    ],
    "SELFOPT-1703": [
        "Bridge architect-inventory / host-parse / self-optimize via Cursor-agent playbook with clear JSON contracts",
        "Document how Cursor Web uses CLI bridge alongside MCP ingest_heal_queue / run_closed_loop on private plane",
        "Prefer minimal MCP surface growth (no new edge tools); keep public Cloud Run autonomy-edge unchanged",
        "Do not disable Z3/BMC/decoder gates; never set SYMBOTREE_ALLOW_TOOLS=all on Cloud Run",
        "Ship structural --dry-run / validate when private host absent; optional --with-cli probe",
        "Fan playbook / CLI-MCP contracts / edge-gate / validate checks via async LangGraph mcp_gap_bridge without blocking the event loop",
    ],
    "SELFOPT-1704": [
        "One Cursor-driven iteration: ingest_heal_queue → run_closed_loop dry-run → apply sandbox → list_promote_status",
        "Sandbox artifacts under .symbotree/closed-loop-sandbox/; durable fixtures byte-identical; main_untouched",
        "Ship documented agent prompt pack for the one-iteration loop; private plane stays mutation surface",
        "Document Cursor Web MCP drive (+ optional SELFOPT-1703 CLI bridge); never widen public Cloud Run",
        "Ship structural --dry-run / validate when private host absent; optional --with-cli rehearsal",
        "Fan iteration docs / sandbox contracts / promote-status / dry-run validate via async LangGraph full_heal_iteration without blocking the event loop",
    ],
    "SELFOPT-1705": [
        "Capture CI evidence for heal PR path: fmt / clippy / test / SAST (ci.yml + sast-scan.yml)",
        "Document optional OVERSEER compliance-hook.json artifact contract (no OVERSEER-1401/1402)",
        "Document rollback = close PR / revert sandbox branch; never force-push main",
        "Ship Cursor-agent promote-discipline / gate-evidence prompt pack; private plane stays mutation surface",
        "Keep list_promote_status / sandbox contracts main_untouched; public Cloud Run stays autonomy-edge",
        "Ship structural --dry-run / validate when private host absent; optional --with-closed-loop",
        "Fan gate evidence docs / CI workflow contracts / overseer-hook / promote-status / dry-run validate via async LangGraph gate_evidence_promote without blocking the event loop",
    ],
    "SELFOPT-1706": [
        "Cut v0.0.1-rc3 via CI-1004 release.yml after SELFOPT-1701..1705 merges",
        "Ship Cursor-operator rc3 cut pack + structural dry-run/validate (no live tag / private host required)",
        "Document release lineage: rc1=initial runtime; rc2=dress-rehearsal; rc3=first Cursor-driven heal iteration",
        "Optional Cloud Run edge redeploy remains autonomy-edge; never SYMBOTREE_ALLOW_TOOLS=all",
        "Catalog marks SELFOPT-1700 complete; no pending SELFOPT tickets remain (next-open none)",
        "Fan rc3 cut docs / release.yml contracts / package-validate / catalog-closure / dry-run validate via async LangGraph rc3_cut without blocking the event loop",
    ],
    "CTXPACK-1801": [
        "Add ONE read-only MCP tool pack_context to symbotreed (comprehend/edit modes; args paths|hash, threshold, depth, budget_tokens)",
        "comprehend: STREAM-301..304 thresholded stream + metrics (raw_tokens, stream_tokens, reduction_ratio, context_loss=false)",
        "edit: require exactly one H_node hash; return verbatim bytes for that subtree only — never whole-file dumps",
        "Apply CACHE secret masking before egress; add response budget clamp at the platform.rs dispatch point for ALL tool replies",
        "Static schema prefix once per session; allowlist autonomy + local default; public Cloud Run autonomy-edge unchanged",
        "Test on samples/benchmark: >=75% file-body reduction, edit byte-exactness, clamp marker, secret-mask retention; reuse — no new server / second tool / tokenizer rework",
    ],
    "CTXPACK-1802": [
        "Ship .cursor/mcp.json symbotree-local stdio entry + scripts/cursor_local_mcp.py bridge onto the workspace symbotreed (no tunnel, no new server)",
        "Ship agent rules (.cursor/rules/symbotree-pack-context.mdc) + prompt pack: comprehend by default, never raw-cat, edit only with a single H_node, schema prefix once per session",
        "Session accounting harness reusing STREAM-304 approx_cl100k: per-session totals (system prompt + tool schemas + history + tool replies) packed vs raw baseline over the documented benchmark task list",
        "DoD: >=40% total-session reduction, context_loss=false, per-file STREAM-304 reduction still >=75%, reproducible offline (no GPU / live host / Cloud Run call)",
        "Scope sentinel: reduces LLM session tokens only — never touches heal/promote/release paths or the public Cloud Run allowlist (pack_context stays off autonomy-edge)",
        "Fan Cursor config / prompt-pack / session-metric / secret-hygiene / edge+catalog checks via the async LangGraph session_accounting_validate node without a live daemon",
    ],
    "CTXPACK-1803": [
        "Fix pack_context mode=edit resolving an ambiguous H_node silently: structural hashes match several sites per file, and node_by_hash returns the first",
        "Resolve with the existing AstCache::nodes_by_hash (already used by query_ast_node); accept optional node_id / content_hash disambiguators on the existing tool schema",
        "Refuse ambiguous requests with candidate spans (node_id, kind, start_byte, end_byte, content_hash) — same posture as the multi-file / whole-file refusals",
        "Echo node_id / content_hash / hash_match_count on success; unique-hash edit calls stay byte-for-byte back-compatible",
        "Follow through on the CTXPACK-1802 delivery path: rule R3 + prompt pack pass node_id, regenerate the session report (>=0.40 session reduction, context_loss=false, >=0.75 per-file)",
        "Reuse only: no second MCP tool, no new server, no STREAM-301..304 / tokenizer / CACHE hashing changes; public Cloud Run autonomy-edge unchanged",
    ],
}


def plan_ticket(ticket: Ticket) -> dict[str, Any]:
    hints = IMPLEMENTATION_HINTS.get(
        ticket.id,
        [
            f"Implement {ticket.id}: {ticket.title}",
            f"Follow epic {ticket.epic} requirements in docs/project-files/",
            "Add tests covering acceptance criteria before marking implemented",
        ],
    )
    return {
        "ticket_id": ticket.id,
        "title": ticket.title,
        "epic": ticket.epic,
        "phase": ticket.phase_id,
        "phase_name": ticket.phase_name,
        "status": ticket.status,
        "priority": ticket.priority,
        "paths": ticket.paths,
        "steps": hints,
        "acceptance": [
            "Matches technical requirements in the epic docx",
            "Unit/integration tests cover DoD",
            "Update agents/tickets.yaml status when complete",
        ],
    }
