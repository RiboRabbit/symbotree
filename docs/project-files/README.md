# Symbotree Project Files

Organized planning and specification documents for the **Symbotree** platform
(neuro-symbolic AST engineering engine). Source files were chat-exported `.docx`
artifacts; they are grouped here by role and epic ID.

## How to read these

| Order | Folder | Purpose |
|------:|--------|---------|
| 1 | [`00-architecture/`](00-architecture/) | Master technical specification |
| 2 | [`01-master-plans/`](01-master-plans/) | Prioritized roadmap + full ticket matrix |
| 3 | [`02-foundation-devx/`](02-foundation-devx/) | Monorepo setup, CI/CD, CLI/QA/OBS, oversight |
| 4 | [`03-core-components/`](03-core-components/) | Components 1–6 implementation tickets |
| 5 | [`04-domain-and-bootstrap/`](04-domain-and-bootstrap/) | Self-hosting, security, quant domain |
| 6 | [`05-autonomy-ops/`](05-autonomy-ops/) | Post–EPIC-000 deploy soak, Cursor MCP, self-heal |
| 7 | [`06-cloud-hosted/`](06-cloud-hosted/) | Hosted Cursor MCP on Docker Hub + Cloud Run |
| 8 | [`07-selfopt/`](07-selfopt/) | Cursor-driven platform self-optimize / heal iteration + rc cut |
| 9 | [`08-ctxpack/`](08-ctxpack/) | Session context packing — LLM token optimization for end clients |
| 10 | [`09-tinf/`](09-tinf/) | Ephemeral private-plane MCP sessions via public infra workflow (**live plane**) |
| 11 | [`10-ciops/`](10-ciops/) | **DISCONTINUED** — cinf CI-ops + local act CI (historical only) |
| 12 | [`11-mcpops/`](11-mcpops/) | MCP-native find → heal → verify on **tinf** |
| 13 | [`12-livebpf/`](12-livebpf/) | Live bpftime install on the **tinf** session host |
| 14 | [`13-platopt/`](13-platopt/) | MCP-strict continuous platform self-heal & optimize (**Phase 25**) |
| 15 | [`14-world/`](14-world/) | Living World Field — evolve `pack_context` (**Phase 27**); WORLD-3600 multi-agent; WORLD-4000 BREF (Phase 51) |
| 16 | [`15-cognitive/`](15-cognitive/) | Cognitive Architect — living-brain architecture mapping onto WORLD/ENGINE |
| 17 | [`16-agent-fluency/`](16-agent-fluency/) | Ultimate Agent Fluency — mission + actuation + verify (**Phase 47**); operator-complete Fluency (**Phase 56**, `AGENT-3730`) |
| 18 | [`17-symbodoc/`](17-symbodoc/) | SymboDoc — documentation claim packing (**Phase 48** complete) + cite-span / pack journal (**Phase 49**, open) |
| 19 | [`19-kernel/`](19-kernel/) | Ultimate Catechism Kernel — Phase 52 closed; habit five is Phase 53 (`CTXPACK-4300`) |
| 19 | [`18-unify/`](18-unify/) | Unified Residual Push + control barriers (UNIFY-2400) — one \((\pi,r)\) operator for rank/roam/evict/soak |
| 20 | [`20-semcache/`](20-semcache/) | Structural context retrieval — identity vs near-match (Phase 54, `CACHE-4400`) |
| — | [`_archive-duplicates/`](_archive-duplicates/) | Byte-identical / text-identical exports |

**Canonical sources of truth**

1. Architecture: `00-architecture/SPEC-SYMBOTREE-2026-V2-MASTER.docx` (`SPEC-SYMBOTREE-2026-V2-MASTER`)
2. Execution order: `01-master-plans/EPIC-000-master-execution-roadmap.docx` (`EPIC-000`)
3. Full ticket catalog: `01-master-plans/master-sprint-plan-all-tickets.docx`

---

## 00 — Architecture

| File | Content |
|------|---------|
| `SPEC-SYMBOTREE-2026-V2-MASTER.docx` | Systems architecture & technical master specification |

## 01 — Master plans

| File | Content |
|------|---------|
| `EPIC-000-master-execution-roadmap.docx` | Phased priority roadmap (Phases 1–5) across all tickets |
| `master-sprint-plan-all-tickets.docx` | Consolidated epic/ticket matrix for agentic execution |

### Roadmap phases (from EPIC-000)

1. **Foundation, DevX & quality gates** — Dev Container, IDE, pre-commit, CI
2. **Core deterministic data pipeline** — Parser + SQLite AST hash cache
3. **Neuro-symbolic integration & execution** — Stream, Engine, Decoder, CLI
4. **Dynamic instrumentation, observability & CI** — eBPF, OBS, SAST/release
5. **Self-hosting & domain adaptations** — Bootstrap, security, quant

### Post–EPIC-000 (Phase 6+)

6. **Autonomous source self-optimization & healing** — Actions soak deploy, Cursor MCP/API, component-wise analyze / heal / optimize (including bugs)
7. **Hosted Cursor MCP runtime** — Private image publish + Google Cloud Run edge for Cursor over HTTPS (free-tier guardrails)
8. **Cursor-driven platform self-optimize** — Private MCP control plane, one full heal iteration, pre-release `v0.0.1-rc3`
9. **Session context packing** — `pack_context` MCP tool + budget clamp; Cursor sessions consume compact symbol streams by default (measured session-token reduction)

### Post–fluency (Phase 48)

48. **SymboDoc documentation claim packing** — claim-addressed docs context (modes on `pack_context`); session accounting dual of CTXPACK; private plane only. **Complete** (`next_open(48)=None`).
49. **Cite-span honesty + pack-reply journal** — claim-bounded docs cite (`pack_docs_cite`) + session ring of 8 (`since=turn:N`); no new MCP tool/mode. **Complete** (`next_open(49)=None`).
56. **Operator-complete Fluency** — negated-implement steal, land budget floor, R1b cheap-first, Cloud Agent pack harbor, live-model soak labels (`AGENT-3730`). **Complete** (`next_open(56)=None`). CACHE-4502 stays parked.
57. **Session pack cite-by-digest** — omit STREAM body on exact `session_pack_reuse=hit` (`CTXPACK-4310`). Hang-off of 4303; not a sixth habit child. **Complete** (`next_open(57)=None`). CACHE-4502 stays parked.

## 02 — Foundation & DevX

| File | Epics | Content |
|------|-------|---------|
| `SETUP-000-monorepo-initialization-devx.docx` | `SETUP-000` | Dev Container, VS Code, IntelliJ, bpftime, Tree-sitter/SQLite bootstrap |
| `CI-1000-github-actions-cicd.docx` | `CI-1000` | Legacy GHA matrix (superseded for PR/push) |
| `CIRCLECI-product-ci.md` | CircleCI | Active product CI (rust/python/bootstrap/sast) |
| `CLI-1100-QA-1200-OBS-1300-operational-gap-tickets.docx` | `CLI-1100`, `QA-1200`, `OBS-1300` | CLI/RPC/MCP, pre-commit & benchmarks, observability glue |
| `OVERSEER-1400-architecture-oversight.docx` | `OVERSEER-1400` | Architect/QA AI continuous compliance tickets |

## 03 — Core components

| File | Epic | Component |
|------|------|-----------|
| `01-PARSER-100-multi-grammar-tree-sitter.docx` | `PARSER-100` | Multi-grammar Tree-sitter ingestion & ASG |
| `PARSER-105-web-application-tree-sitters.md` | `PARSER-105` | Web-application Tree-sitter grammars (HTML/CSS/JSON/YAML/PHP) |
| `02-CACHE-200-sqlite-ast-hash-cache.docx` | `CACHE-200` | Deterministic SQLite AST node hash cache |
| `03-STREAM-300-thresholded-symbol-ranking.docx` | `STREAM-300` | Thresholded symbol ranking / compression stream |
| `04-ENGINE-400-neuro-symbolic-reasoning.docx` | `ENGINE-400` | LLM + Z3 neuro-symbolic reasoning engine |
| `ENGINE-405-interpret-honesty-notes.md` | `ENGINE-405` | No-supported-match is success; requested vs actual backend |
| `05-DECODER-500-local-ast-surgery.docx` | `DECODER-500` | Local AST surgery decoder & deterministic patching |
| `06-INSTRUMENT-600-ebpf-instrumentation.docx` | `INSTRUMENT-600` | AST-driven eBPF / bpftime instrumentation |

## 04 — Domain & bootstrap

| File | Epics | Content |
|------|-------|---------|
| `BOOTSTRAP-700-and-SECURITY-800.docx` | `BOOTSTRAP-700`, `SECURITY-800` | Self-hosting compiler stages + zero-trust security |
| `QUANT-900-algorithmic-options-trading.docx` | `QUANT-900` | Python→C++ quant / options trading pipeline |

## 05 — Autonomy ops

| File | Epics | Content |
|------|-------|---------|
| `AUTONOMY-1500-source-self-optimize-heal.docx` | `AUTONOMY-1500` | Actions soak deploy, Cursor MCP/API, component-wise self-heal/optimize (incl. bugs) |

## 06 — Cloud hosted

| File | Epics | Content |
|------|-------|---------|
| `CLOUD-1600-dockerhub-cloud-run-cursor-mcp.md` | `CLOUD-1600` | Docker Hub private mirror + Cloud Run hosted MCP for Cursor (post–AUTONOMY-1500) |
| `CLOUD-1601-hosted-mcp-adr.md` | `CLOUD-1601` | ADR: GHCR primary, Cloud Run edge topology, free-tier envelope, threat model, secrets |
| `CLOUD-1602-multi-registry-publish.md` | `CLOUD-1602` | Optional Docker Hub private mirror via Actions secrets; GHCR remains primary |
| `CLOUD-1603-cloud-run-mcp-service.md` | `CLOUD-1603` | Cloud Run entrypoint on `$PORT`, `/health`, gcloud/Terraform free-tier skeleton |

## 07 — Self-optimize (Cursor-driven)

| File | Epics | Content |
|------|-------|---------|
| `SELFOPT-1700-cursor-platform-self-optimize.md` | `SELFOPT-1700` | Private Cursor MCP control plane, one full heal/optimize iteration, cut `v0.0.1-rc3` |
| `SELFOPT-1701-private-cursor-mcp-plane.md` | `SELFOPT-1701` | Private soak control plane (`autonomy`\|gated `all`), Cursor Web stdio split-args, edge vs private |
| `cursor-mcp-private-plane.json.example` | `SELFOPT-1701` | Cursor Command/stdio MCP snippet for private plane URL + env token |
| `SELFOPT-1702-platform-source-mount.md` | `SELFOPT-1702` | Private-plane repo/fixture mount; slim public Cloud Run hello.py only |
| `SELFOPT-1703-mcp-gap-bridge.md` | `SELFOPT-1703` | Cursor playbook bridging architect-inventory / host-parse / self-optimize CLIs alongside MCP closed-loop |
| `SELFOPT-1704-one-full-cursor-self-heal-iteration.md` | `SELFOPT-1704` | One full Cursor self-heal iteration path + sandbox promote |
| `SELFOPT-1704-agent-prompt-pack.md` | `SELFOPT-1704` | Ready-to-copy agent prompt for the one-iteration loop |
| `SELFOPT-1705-gate-evidence-promote.md` | `SELFOPT-1705` | CI gate evidence + promote discipline (never force-push main) |
| `SELFOPT-1705-agent-prompt-pack.md` | `SELFOPT-1705` | Ready-to-copy promote-discipline / gate-evidence prompt |
| `SELFOPT-1706-pre-release-cut-rc3.md` | `SELFOPT-1706` | Pre-release cut `v0.0.1-rc3` via CI-1004; optional autonomy-edge redeploy |
| `SELFOPT-1706-agent-prompt-pack.md` | `SELFOPT-1706` | Ready-to-copy Cursor-operator rc3 cut prompt |

## 08 — Session context packing (token optimization)

| File | Epics | Content |
|------|-------|---------|
| `CTXPACK-1800-session-context-packing.md` | `CTXPACK-1800` | One `pack_context` MCP tool (comprehend/edit) + response budget clamp in symbotreed; Cursor default-on packing; session-level token accounting |
| `CTXPACK-2100-pack-path-hotpath-cleanup.md` | `CTXPACK-2100` | Pack/cache hot-path cleanup (pre_had_*, warm skip, prepare hoist) — **complete** |
| `CTXPACK-2200-pack-path-graph-fuse.md` | `CTXPACK-2200` | Single AST materialization + ASG fetch on ranked pack — **complete** |
| `CTXPACK-2300-dense-pagerank.md` | `CTXPACK-2300` | Dense PageRank (`HashMap` → `Vec` / adjacency arrays) — **complete** (phase 21) |
| `CTXPACK-2301-dense-adjacency-design.md` | `CTXPACK-2301` | Dense layout design + spike measurements (CSR + freeze draft) — **implemented** |
| `CTXPACK-2302-dense-pagerank-impl.md` | `CTXPACK-2302` | Implement dense PageRank behind same public API — **implemented** |
| `CTXPACK-2303-dense-pagerank-freeze-proof.md` | `CTXPACK-2303` | Freeze / ratchet proof + LangGraph closeout — **implemented** (bit-identical dense baseline ratified) |
| `CTXPACK-2400-surgical-heal-cache-install.md` | `CTXPACK-2400` | Surgical heal-path cache install (`upsert_parse` → `install_subtree`) — **complete** (phase 22) |
| `CTXPACK-2401-heal-loop-architecture.md` | `CTXPACK-2401` | Heal-loop architecture + before-state counters — **implemented** |
| `CTXPACK-2402-surgical-commit-impl.md` | `CTXPACK-2402` | Implement surgical cache commit — **implemented** |
| `CTXPACK-2403-surgical-commit-freeze.md` | `CTXPACK-2403` | Fidelity / merkle / rollback / MVCC freeze + close — **implemented** |
| `CTXPACK-phase23-parked-followons-go-nogo.md` | Mode A | Phase-23 go/no-go (opened 2500 under product ask) |
| `CTXPACK-2500-excise-inject-lca-install-planner.md` | `CTXPACK-2500` | Excise / Inject / LCA surgical install planner — **complete** (phase 23) |
| `CTXPACK-2501-install-planner-architecture.md` | `CTXPACK-2501` | Install-planner architecture + before-state — **implemented** |
| `CTXPACK-2502-install-planner-impl.md` | `CTXPACK-2502` | Implement install planner — **implemented** |
| `CTXPACK-2503-install-planner-freeze.md` | `CTXPACK-2503` | Freeze / LangGraph closeout — **implemented** |
| `CTXPACK-2600-root-child-surgical-install.md` | `CTXPACK-2600` | Root-child surgical install (close remaining F2) — **complete** (phase 24) |
| `CTXPACK-2601-root-child-architecture.md` | `CTXPACK-2601` | Root-child F2 architecture + before-state — **implemented** |
| `CTXPACK-2602-root-child-impl.md` | `CTXPACK-2602` | Implement L3d/L3e root-child install — **implemented** |
| `CTXPACK-2603-root-child-freeze.md` | `CTXPACK-2603` | Freeze / LangGraph closeout — **implemented** |
| `CTXPACK-4300-habit-five-epic.md` | `CTXPACK-4300` | Phase 53 Set 1 habit five (not CTXPACK-2700; Phase 52 closed) |
| `CTXPACK-4301-first-tool-telemetry-notes.md` | `CTXPACK-4301` | PARK-S1-2 first-tool + shadow `would_refuse` — **implemented** |
| `CTXPACK-4305-use-pack-context-refuse-notes.md` | `CTXPACK-4305` | PARK-S1-4 flag-off refuse aliasing `capability_denied` — **implemented** |
| `CTXPACK-4310-session-pack-cite-notes.md` | `CTXPACK-4310` | Hang-off of 4303: omit STREAM body on exact hit (cite-by-digest) — **implemented** |

## 09 — Ephemeral private-plane MCP sessions (TINF)

| File | Epics | Content |
|------|-------|---------|
| `TINF-2500-ephemeral-private-plane-mcp-sessions.md` | `TINF-2500` | Public infra repo hosts ephemeral Tailscale MCP sessions; product CI untouched |
| `TINF-2501-single-workflow-session.md` | `TINF-2501` | Single `n1.yml` workflow_dispatch session (secrets/vars, manual Tailscale, hold ≤360m) |
| `n1.yml` | `TINF-2501` | Mirror of infra `.github/workflows/n1.yml` (apply to infra repo only) |

## 10 — CI-ops / cinf — DISCONTINUED

> **Retired.** Live private-plane MCP is **tinf** only. See
> [`10-ciops/DISCONTINUED.md`](10-ciops/DISCONTINUED.md). Files below are
> provenance; do not reopen cinf or local-act CI work.

| File | Epics | Content |
|------|-------|---------|
| `DISCONTINUED.md` | — | Retirement notice (tinf-only plane) |
| `CIOPS-2600-cinf-github-actions-mcp.md` | `CIOPS-2600` | Historical: cinf Actions CI-ops MCP |
| `CIOPS-2601-cinf-obfuscated-session-workflow.md` | `CIOPS-2601` | Historical: obfuscated `n1.yml` on cinf |
| `CIOPS-2602-actions-mcp-tools-allowlist.md` | `CIOPS-2602` | Historical: Actions MCP tools + `ci-ops` |
| `CIOPS-2603-cinf-wire-ci-ops-session.md` | `CIOPS-2603` | Historical: wire cinf daemon to `ci-ops` |
| `CIOPS-2604-desktop-architect-smoke.md` | `CIOPS-2604` | Historical: desktop smoke |
| `CIOPS-2604-smoke-evidence.json` | `CIOPS-2604` | Historical evidence |
| `n1.yml` | `CIOPS-2601` | Historical obfuscated cinf workflow mirror |
| `CIOPS-2700-capacity-aware-local-ci-mcp.md` | `CIOPS-2700` | Historical: local act CI epic |
| `CIOPS-2701` … `CIOPS-2902` | `CIOPS-2700`+ | Historical local-act tickets (see folder) |

## 11 — MCPOPS (MCP-native find → heal → verify on tinf)

| File | Epic / ticket | Content |
|------|---------------|---------|
| `MCPOPS-3000-mcp-native-find-heal-verify.md` | `MCPOPS-3000` | Epic: MCP-attested defect loop on **tinf** |
| `MCPOPS-3001-local-ci-heal-ingest.md` | `MCPOPS-3001` | **Cancelled** — local CI ingest (cinf path) |
| `MCPOPS-3003-closed-loop-dry-run-tinf.md` | `MCPOPS-3003` | Closed-loop dry_run → promote status on **tinf** |
| `MCPOPS-3003-tinf-evidence.json` | `MCPOPS-3003` | Redacted MCP attestation evidence |
| `MCPOPS-3004-probe-telemetry-honesty-tinf.md` | `MCPOPS-3004` | Probe/telemetry honesty on **tinf** |
| `MCPOPS-3004-tinf-evidence.json` | `MCPOPS-3004` | Redacted MCP attestation evidence |
| `MCPOPS-3005-catalog-evidence-gate.md` | `MCPOPS-3005` | Catalog + LangGraph evidence gate / epic close |

## 12 — Live bpftime on tinf (LIVEBPF)

| File | Epic / ticket | Content |
|------|---------------|---------|
| `TINF-3100-live-bpftime-on-tinf.md` | `TINF-3100` | Epic: install live bpftime CLI/agent on **tinf** host |
| `TINF-3101-host-bpftime-bootstrap.md` | `TINF-3101` | Host deps + `bootstrap_bpftime.sh` in `n1.yml` |
| `TINF-3102-daemon-env-boot-smoke.md` | `TINF-3102` | `PATH` / `SYMBOTREE_BPFTIME_HOME` + boot smoke |
| `TINF-3103-mcp-live-probe-attestation.md` | `TINF-3103` | MCP-attested `live=true` on **tinf** |
| `TINF-3104-catalog-evidence-gate.md` | `TINF-3104` | Catalog + LangGraph evidence gate / epic close |

## Epic index

| Epic ID | Name | Location |
|---------|------|----------|
| `EPIC-000` | Master execution plan & roadmap | `01-master-plans/` |
| `OVERSEER-1400` | Autonomous architecture oversight & QA | `02-foundation-devx/` |
| `SETUP-000` | Monorepo initialization & DevX | `02-foundation-devx/` |
| `CI-1000` | GitHub Actions CI/CD & security pipelines (PR/push CI moved to CircleCI) | `02-foundation-devx/` |
| `QA-1200` | Local quality gates & benchmarks | `02-foundation-devx/` |
| `CLI-1100` | Core agentic orchestrator & CLI | `02-foundation-devx/` |
| `OBS-1300` | Structured observability | `02-foundation-devx/` |
| `PARSER-100` | Multi-grammar ingestion & ASG | `03-core-components/` |
| `CACHE-200` | Deterministic AST state management | `03-core-components/` |
| `STREAM-300` | Thresholded symbol ranking stream | `03-core-components/` |
| `ENGINE-400` | Neuro-symbolic reasoning engine | `03-core-components/` |
| `DECODER-500` | Local AST surgery decoder | `03-core-components/` |
| `INSTRUMENT-600` | AST-driven eBPF instrumentation | `03-core-components/` |
| `BOOTSTRAP-700` | Self-hosting & compiler bootstrapping | `04-domain-and-bootstrap/` |
| `SECURITY-800` | Cybersecurity zero trust | `04-domain-and-bootstrap/` |
| `QUANT-900` | Algorithmic execution & risk gatekeeping | `04-domain-and-bootstrap/` |
| `AUTONOMY-1500` | Autonomous source self-optimization & healing | `05-autonomy-ops/` |
| `CLOUD-1600` | Hosted Cursor MCP runtime (Docker Hub + Cloud Run) | `06-cloud-hosted/` |
| `SELFOPT-1700` | Cursor-driven platform self-optimize & heal iteration | `07-selfopt/` |
| `CTXPACK-1800` | Session context packing (LLM token optimization) | `08-ctxpack/` |
| `CTXPACK-2100` | Pack-path hot-path cleanup | `08-ctxpack/` |
| `CTXPACK-2200` | Pack-path graph fuse / single AST materialization | `08-ctxpack/` |
| `CTXPACK-2300` | Dense PageRank (HashMap → Vec / adjacency arrays) — **complete** | `08-ctxpack/` |
| `CTXPACK-2400` | Surgical heal-path cache install (`upsert_parse` → `install_subtree`) — **complete** | `08-ctxpack/` |
| `CTXPACK-2500` | Excise / Inject / LCA surgical install planner — **complete** | `08-ctxpack/` |
| `CTXPACK-2600` | Root-child surgical install (close remaining F2) — **complete** | `08-ctxpack/` |
| `TINF-2500` | Ephemeral private-plane MCP sessions (public infra) — **live plane** | `09-tinf/` |
| `CIOPS-2600` | ~~CI-ops MCP over Tailscale (`cinf`)~~ **DISCONTINUED** | `10-ciops/` |
| `CIOPS-2700` | ~~Capacity-aware local CI on cinf~~ **DISCONTINUED** | `10-ciops/` |
| `CIOPS-2800` | ~~Local CI act non-interactive~~ **DISCONTINUED** | `10-ciops/` |
| `CIOPS-2900` | ~~Local CI act event payload~~ **DISCONTINUED** | `10-ciops/` |
| `MCPOPS-3000` | MCP-native find → heal → verify on **tinf** | `11-mcpops/` |
| `TINF-3100` | Live bpftime on **tinf** session host | `12-livebpf/` |
| `PLATOPT-3200` | MCP-strict continuous platform self-heal & optimize | `13-platopt/` |
| `WORLD-3300` | Living World Field — evolve `pack_context` (Phase 27, open) | `14-world/` |

## 13 — Platform self-heal / optimize (PLATOPT)

| File | Epic / ticket | Content |
|------|---------------|---------|
| `PLATOPT-3200-mcp-strict-platform-self-heal-optimize.md` | `PLATOPT-3200` | Epic: continuous MCP-strict self-heal/optimize across all crates |
| `PLATOPT-3201-architect-mcp-inventory.md` | `PLATOPT-3201` | Batched `pack_context` + `query_ast_node` inventory |
| `PLATOPT-3201-inventory-evidence.json` | `PLATOPT-3201` | Redacted MCP inventory evidence (files + queries + summary) |
| `PLATOPT-3201-agent-prompt-pack.md` | `PLATOPT-3201` | Ready-to-copy Architect inventory agent prompt |
| `PLATOPT-3202-multi-signal-ingest.md` | `PLATOPT-3202` | SAST/CI/soak/tests → heal queue |
| `PLATOPT-3203-probe-telemetry-ingest.md` | `PLATOPT-3203` | Live probe telemetry → heal queue |
| `PLATOPT-3204-component-closed-loop-campaign.md` | `PLATOPT-3204` | Component-wise closed-loop dry-run → sandbox |
| `PLATOPT-3205-blast-radius-policy.md` | `PLATOPT-3205` | Blast-radius / heal policy governor |
| `PLATOPT-3205-agent-prompt-pack.md` | `PLATOPT-3205` | Agent prompt pack for policy governor |
| `PLATOPT-3206-cadence-catalog-gate.md` | `PLATOPT-3206` | Continuous cadence + catalog / LangGraph gate |
| `OPT-council-architecture-20260826.md` | OPT-evict-b-exact / warm-skip / \(k\)-search / nxdomain / pagerank-order / ident | Council analysis + Phase 0–3 OPT ships; `live_proven_post_redeploy` on `7128193`; P7 locked |
| `OPT-live-mcp-post-redeploy-evidence.json` | OPT-council | Live private-plane MCP matrix after tinf n1 redeploy of PR #306 |

## 14 — Living World Field (WORLD) — Phase 27

| File | Epic / ticket | Content |
|------|---------------|---------|
| `WORLD-3300-living-world-pack-context.md` | `WORLD-3300` | Epic: land/roam/travel/probe/evolve + KPI contracts + ultimate scope |
| `WORLD-3300-ultimate-epochs.md` | `WORLD-3300` | E0–E∞ charter (product-gated follow-ons) |
| `WORLD-3300-agent-prompt-pack.md` | `WORLD-3300` | Ready-to-copy agent prompt |
| `WORLD-3301-living-world-architecture-adr.md` | `WORLD-3301` | ADR — modes, C1–C8, KPIs (pending) |
| `WORLD-3302-world-session-land-roam.md` | `WORLD-3302` | World session + land/roam (pending) |
| `WORLD-3303-hierarchical-travel-corridor.md` | `WORLD-3303` | Travel A* + corridor probe (pending) |
| `WORLD-3304-ontology-contextual-sigma.md` | `WORLD-3304` | Ontology + contextual σ (implemented) |
| `WORLD-3305-diff-evolve-kpi-ratchet.md` | `WORLD-3305` | Diff evolve + Merkle + ratchet (implemented) |
| `WORLD-3306-clinic-ultimate-scope-gate.md` | `WORLD-3306` | Clinic bridge + epic gate (pending) |
| `WORLD-3600-world-repo-multi-agent-epic.md` | `WORLD-3600` | World↔Repo multi-agent field (Phase 46; 3608 single-host proven) |
| `WORLD-4000-budgeted-repo-engram-field-epic.md` | `WORLD-4000` | Budgeted Repo Engram Field — quotient dual + site trails + PEG (Phase 51) |
| `WORLD-4000-agent-prompt-pack.md` | `WORLD-4000` | Agent rules: no whole-repo pack, no chat bus, no new MCP tool |
| `WORLD-4001-architecture-adr.md` | `WORLD-4001` | ADR Accepted: QEF + PEG + B1–B8 + estimator gates |
| `WORLD-4001-feasibility-evidence.json` | `WORLD-4001` | Closed-form + MC + live land/roam baseline |
| `WORLD-4001-feasibility-notes.md` | `WORLD-4001` | Estimator how-to; 4002+ not in this ticket |
| `WORLD-4002-site-engram-ledger-notes.md` | `WORLD-4002` | Site engram ledger: append-only Merkle trail per H_node |
| `WORLD-4002-site-engram-ledger-evidence.json` | `WORLD-4002` | B2 fixture + complexity + live land/roam/evolve honesty |
| `WORLD-4003-quotient-replay-notes.md` | `WORLD-4003` | Quotient hot set Λ_hot + evolve replay into Evict_B |
| `WORLD-4003-quotient-replay-evidence.json` | `WORLD-4003` | B1 hot-set + never_reland + local CI + live land/roam/evolve |
| `WORLD-4004-peg-protocol-notes.md` | `WORLD-4004` | Prediction-Error Gossip (not chat): frozen τ, lease-gated emit |
| `WORLD-4004-peg-protocol-evidence.json` | `WORLD-4004` | B4/B6 fixture + complexity + live land/roam/evolve honesty |
| `WORLD-4005-team-fluency-notes.md` | `WORLD-4005` | Team Fluency compiler: K next_calls from 3606 plan; PEG focus hints |
| `WORLD-4005-team-fluency-evidence.json` | `WORLD-4005` | Fixture follow-rate ≥0.95; Job A non-steal; mcp_tools_new=0 |
| `WORLD-4006-engram-meaning-notes.md` | `WORLD-4006` | Fail-closed Hess/NLI on engram STREAM summaries; Hamming emit unchanged |
| `WORLD-4006-engram-meaning-evidence.json` | `WORLD-4006` | Gold fixture admits; hallucinated ε refuse; mcp_tools_new=0 |
| `WORLD-4007-k-agent-eval-notes.md` | `WORLD-4007` | K-agent PEG vs chat vs solo eval harness (B5); live swarm honesty |
| `WORLD-4007-k-agent-eval-evidence.json` | `WORLD-4007` | Closed-form W6; p→1 miss; live_K_agent_cursor_swarm=false |
| `WORLD-4008-bref-fleet-gate-notes.md` | `WORLD-4008` | BREF fleet KPI gate (B1–B8); 3405 fail-closed; phase_51_complete⇔gate_pass |
| `WORLD-4008-bref-fleet-gate-evidence.json` | `WORLD-4008` | Conjunction evaluator; fixture-only gate_pass=false; no WORLD-4009 |
| `WORLD-4010-ecc-graphify-research.md` | `WORLD-4010` | Research: ECC + Graphify ideas triaged ship/rebin/park/refuse into WORLD/Fluency (`mcp_tools_new=0`) |
| `WORLD-4010-ecc-graphify-research-evidence.json` | `WORLD-4010` | Clone SHAs, Fluency digest_ids, clamped dual-file pack honesty |
| `WORLD-4010-agent-prompt-pack.md` | `WORLD-4010` | Copy-paste next-agent prompt; implements WORLD-4011 only |
| `WORLD-4011-cross-file-edge-honesty.md` | `WORLD-4011` | Charter: CACHE-201 second-pass EXTRACTED/INFERRED/AMBIGUOUS edges; no new MCP tool |
| `WORLD-4011-cross-file-edge-honesty-evidence.json` | `WORLD-4011` | Schema v9 migrate; fixture counts; roam/quest/travel honesty; mcp_tools_new=0 |
| `WORLD-4013-symbol-travel.md` | `WORLD-4013` | Quest/travel bind path::name via query_ast_node; named_miss on 0/N>1; no new MCP tool |
| `WORLD-4013-symbol-travel-evidence.json` | `WORLD-4013` | EXTRACTED caller→foo; INFERRED unique_n; AMBIGUOUS/miss named_miss; mcp_tools_new=0 |
| `WORLD-4014-evolve-edge-delta.md` | `WORLD-4014` | Evolve `edge_delta` EXTRACTED add/remove + optional INFERRED added; Evict_B; no new MCP tool |
| `WORLD-4014-evolve-edge-delta-evidence.json` | `WORLD-4014` | Empty Δ zeros + H(S) idempotent; EXTRACTED add/remove; INFERRED never surgery; mcp_tools_new=0 |
| `WORLD-4012-community-tint.md` | `WORLD-4012` | Community tint + builtin-noise-filtered god-degree on land/roam/quest hubs; continents stay crates; no new MCP tool |
| `WORLD-4012-community-tint-evidence.json` | `WORLD-4012` | Deterministic community_id; Mock/AMBIGUOUS not god; quest tie-break; mcp_tools_new=0 |
| `WORLD-4015-scip-ingest.md` | `WORLD-4015` | SCIP-JSON extractor adapter into CACHE-201 `scip_ref`; stubs never dangle; not `H_node` |
| `WORLD-4015-scip-ingest-schema.json` | `WORLD-4015` | Honesty: `role=extractor_adapter`; not identity |
| `WORLD-4015-scip-ingest-fixture.json` | `WORLD-4015` | In-corpus `foo` + missing `external_bar` stub |
| `WORLD-4015-scip-ingest-evidence.json` | `WORLD-4015` | Refuse-as-identity; 4011 calls survive; `|P|==20`; `mcp_tools_new=0` |
| `WORLD-4000-final-live-envelope-notes.md` | `WORLD-4000` Final | Pass D live envelope; `gate_pass=true`; optional B5/B7 quarantined |
| `WORLD-4000-final-live-envelope-evidence.json` | `WORLD-4000` Final | Land/roam/lease-apply/evolve; quiet evolve stays fixture_only |

## 16 — Ultimate Agent Fluency (AGENT) — Phase 47

| File | Epic / ticket | Content |
|------|---------------|---------|
| `AGENT-3700-ultimate-fluency-epic.md` | `AGENT-3700` | Parent epic: mission/actuation/verify; F1–F14; tickets 3701–3714 |
| `AGENT-3730-operator-complete-epic.md` | `AGENT-3730` | Phase 56 operator-complete Fluency; next_open(56)=None; AGENT-3735 arrived |
| `AGENT-3730-parking-lot.md` | `AGENT-3730` | Q5/Q7 refuses; CACHE-4502 stays parked |
| `AGENT-3700-agent-prompt-pack.md` | `AGENT-3700` | Ready-to-copy agent prompt |
| `AGENT-3701-ultimate-fluency-adr.md` | `AGENT-3701` | ADR + gap matrix + \(J\) freeze |
| `AGENT-3701-ultimate-fluency-evidence.json` | `AGENT-3701` | Charter baselines / portfolio \(\mathbb{E}[\Gamma]\) |
| `AGENT-3702-mission-compiler-notes.md` | `AGENT-3702` | Mission compiler notes + MCP refuse path |
| `AGENT-3702-agent-prompt-pack.md` | `AGENT-3702` | Cursor skill / prompt consuming `next_calls[]` |
| `AGENT-3702-mission-compiler-evidence.json` | `AGENT-3702` | Land-skip / first-call / follow-rate gates |
| `FLUENCY.md` | Fluency | Product name + Mut (3715) + comprehend FILE (3716) + continuation (3717/3718) + Ponytail implement (3719) |
| `AGENT-3715-fluency-mutate-template-notes.md` | `AGENT-3715` | Graduate K_core Mut playbook Full without stealing Job A |
| `AGENT-3715-fluency-mutate-template-evidence.json` | `AGENT-3715` | Mut Ĵ=270 / Job A Ĵ=220 / `mcp_tools_new=0` |
| `AGENT-3715-live-mcp-evidence.json` | `AGENT-3715` | Live private-plane Mut dry_run + Job A after PR #308 redeploy |
| `AGENT-3716-comprehend-known-file-notes.md` | `AGENT-3716` | Pack known FILE without land; improve-fluency explores |
| `AGENT-3716-comprehend-known-file-evidence.json` | `AGENT-3716` | Ĵ=80 file pack / follow-rate 1.0 / `mcp_tools_new=0` |
| `AGENT-3717-fluency-continue-notes.md` | `AGENT-3717` | Refuse-as-playbook continuation (`--last-reply`) |
| `AGENT-3717-fluency-continue-evidence.json` | `AGENT-3717` | bind_edit Ĵ=20 / same_payload_retry / Job A non-regress |
| `AGENT-3718-fluency-named-miss-notes.md` | `AGENT-3718` | Named miss → comprehend; `advance` not fake `bind_edit` |
| `AGENT-3718-fluency-named-miss-evidence.json` | `AGENT-3718` | named_miss Ĵ=20 / hash absent / Job A non-regress |
| `AGENT-3718-live-mcp-evidence.json` | `AGENT-3718` | Live private-plane named-miss + Mut dry_run after PR #314 redeploy |
| `FLUENCY.md` (Ponytail rail) | `AGENT-3719` | `ponytail_implement` Ĵ=240; reuse query+comprehend; Job A / Mut / explore non-regress |
| `AGENT-3721-prompt-ir-fluency-upgrade.md` | `AGENT-3721` | Prompt-IR + lexicon + Council/Ponytail; structure-only leak harvest |
| `AGENT-3722-agent-affinity-ultimate-fluency.md` | `AGENT-3722` | Face + playbooks + orchestration charter (no persona playbooks) |
| `AGENT-3722-agent-affinity-card.md` | `AGENT-3722` | Portable compile-first SOP for any MCP agent |
| `AGENT-3722-affinity-taxonomy.json` | `AGENT-3722` | Face shapes; banned persona ids; leak-structure spend |
| `AGENT-3722-live-sock-evidence.json` | `AGENT-3722` | Local `.symbotree/mcp.sock` pack + council `done` |
| `AGENT-3722-face-envelope-evidence.json` | `AGENT-3722` | Phase 1 Face on compile JSON; ΔJ=0; \|P\|=20 |
| `AGENT-3722-lovability-suite-evidence.json` | `AGENT-3722` | Phase 3 F15–F18 scripted eval; all rates 1.0 |
| `AGENT-3722-self-evolution-runbook.md` | `AGENT-3722` | Phase 4 SOP: product-ask → council → implement → verify → soak |
| `AGENT-3722-self-evolution-evidence.json` | `AGENT-3722` | Phase 4 compile-loop lock; Ponytail reuse; Phase 5 not opened |
| `AGENT-3740-promptir-connect-trace.md` | `AGENT-3740` | PromptIR `graph_path`: two names + connect/trace → query×2 then `mode=travel`; no 33rd playbook |
| `AGENT-3740-promptir-connect-trace-evidence.json` | `AGENT-3740` | query×2 travel; non-steal; named_miss; `\|P\|≤32`; `mcp_tools_new=0` |
| `AGENT-3740-prompt-ir-golden.json` | `AGENT-3740` | Sidecar PromptIR golden (≥3 connect/trace goals); 3721 existing rows unrewritten |
| `AGENT-3741-phase-boundary-compact.md` | `AGENT-3741` | Continuation Face compact hint at phase boundaries when `tokens_per_goal` / `would_have_raw_tokens` ≥ 8000; no host `/compact` |
| `AGENT-3741-phase-boundary-compact-evidence.json` | `AGENT-3741` | Hot meters → hint; absent/below → none; 3740 query×2 preserved; `\|P\|≤32`; `mcp_tools_new=0` |
| `AGENT-3742-playbooks-fingerprint.md` | `AGENT-3742` | PLAYBOOKS `{id, fingerprint}` sidecar of canonical `next_calls[0]` matchers (ECC `hooks.metadata.json` analog); not a 21st playbook |
| `AGENT-3742-playbooks-fingerprint.json` | `AGENT-3742` | Committed `|P|=20` first-call fingerprints + soak `tools/list` names; CI fail on drift |
| `AGENT-3742-playbooks-fingerprint-evidence.json` | `AGENT-3742` | Sidecar lock; path/name stable; connect/trace non-steal; `\|P\|≤32`; `mcp_tools_new=0` |
| `AGENT-3743-observation-eval.md` | `AGENT-3743` | Parked observation JSONL + ecc2-shaped eval for **future** playbook pins; not a 21st playbook |
| `AGENT-3743-observation-schema.json` | `AGENT-3743` | Instinct-contract schema (`trigger`/`confidence`/`domain`/`scope`/`evidence`) |
| `AGENT-3743-observation-fixture-corpus.jsonl` | `AGENT-3743` | Project-hash scoped fixture observations (not live PLAYBOOKS) |
| `AGENT-3743-eval-fixture-samples.jsonl` | `AGENT-3743` | Unique-seed eval samples (mean-ΔJ / win-rate) |
| `AGENT-3743-observation-eval-evidence.json` | `AGENT-3743` | Q-load+Cal promotion gate; rollback pointer; `\|P\|==20`; `mcp_tools_new=0` |

## 17 — SymboDoc Documentation Claim Packing — Phase 48

| File | Epic / ticket | Content |
|------|---------------|---------|
| `SYMBODOC-3800-documentation-claim-packing-epic.md` | `SYMBODOC-3800` | Parent epic: claim pack dual of CTXPACK; tickets 3801–3810 |
| `SYMBODOC-3800-v2-iso-vocab-anchor-ppr.md` | `SYMBODOC-3811` | Adaptive prefix, MUST-as-anchor, PPR roam, evolve Δ |
| `SYMBODOC-3811-iso-vocab-ppr-evolve.md` | `SYMBODOC-3811` | Implementation notes + live post-redeploy matrix |
| `SYMBODOC-3811-live-mcp-evidence.json` | `SYMBODOC-3811` | Live private-plane MCP smoke after n1 redeploy |
| `SYMBODOC-3800-engine-prefill-evict-metrics.md` | `SYMBODOC-3811` | ENGINE-401 TTFT/thermal + Evict_B numbers |
| `SYMBODOC-3800-engine-physics-chemistry-v3.md` | `SYMBODOC-3811` | Attention/KV/van't Hoff/Kraft/Q10 ratchet |
| `SYMBODOC-3800-agent-prompt-pack.md` | `SYMBODOC-3800` | Ready-to-copy agent rules for docs modes |
| `SYMBODOC-3801-architecture-adr.md` | `SYMBODOC-3801` | ADR Accepted: D1–D18 + v3 P9–P18 + EC1–EC12 freeze |
| `SYMBODOC-3802-claim-ir-claimcache.md` | `SYMBODOC-3802` | Claim IR + \(H_{claim}\) + ClaimCache |
| `SYMBODOC-3803-ingress-extract.md` | `SYMBODOC-3803` | OpenAPI/MD/HTML ingress + extract |
| `SYMBODOC-3804-osmotic-pack-guards.md` | `SYMBODOC-3804` | Osmotic pack + Doc-R1b + MUST-Split |
| `SYMBODOC-3805-hess-nli-gate.md` | `SYMBODOC-3805` | Fail-closed entailment gate |
| `SYMBODOC-3806-freshness-pins.md` | `SYMBODOC-3806` | Version pins + webhook freshness |
| `SYMBODOC-3807-conflict-cheeger-ising.md` | `SYMBODOC-3807` | Conflict priority; optional spectral/Ising |
| `SYMBODOC-3808-mcp-docs-modes-rules.md` | `SYMBODOC-3808` | MCP modes + rules + private allowlist |
| `SYMBODOC-3809-session-accounting.md` | `SYMBODOC-3809` | Session harness + Dual-Baseline report |
| `SYMBODOC-3810-edge-suite-poa.md` | `SYMBODOC-3810` | EC1–EC12 suite + PoA; `gate_pass=true` (ρ=0.4452) |
| `SYMBODOC-3810-endstate-poa-evidence.json` | `SYMBODOC-3810` | Committed PoA aggregator (3714 pattern) |
| `SYMBODOC-3810-session-report.json` | `SYMBODOC-3810` | v2-since Dual-Baseline remeasure; not a 3809 recook |
| `SYMBODOC-3810-live-mcp-evidence.json` | `SYMBODOC-3810` | Live docs smokes; Dual-Baseline ρ is the harness, not live MCP |
| `SYMBODOC-3900-cite-span-journal-epic.md` | `SYMBODOC-3900` | Phase 49 epic: cite-span cap + pack-reply ring of 8 |
| `SYMBODOC-3901-architecture-adr.md` | `SYMBODOC-3901` | ADR D19–D28; measure \(r\); no daemon rewrite |
| `SYMBODOC-3901-span-ratio.json` | `SYMBODOC-3901` | Empirical \(Q_{0.95}(e/c)\); pinned \(r=17\) |
| `SYMBODOC-3902-span-ratio-clamp.md` | `SYMBODOC-3902` | Feature D — clamp on `pack_docs_cite` |
| `SYMBODOC-3903-pack-reply-journal.md` | `SYMBODOC-3903` | Feature C — session ring + `since=turn:N` |
| `SYMBODOC-3904-edge-suite-poa.md` | `SYMBODOC-3904` | Phase 49 PoA close |
| `SYMBODOC-3904-endstate-poa-evidence.json` | `SYMBODOC-3904` | Phase 49 Proof of Arrival (`gate_pass=true`; \(r=17\)) |
| `SYMBODOC-3904-live-mcp-evidence.json` | `SYMBODOC-3904` | Live private-plane MCP smokes after n1 redeploy of PR #303; not Dual-Baseline \(\rho\) |

## 18 — Unify (residual / CLF–CBF)

| File | Content |
|------|---------|
| `UNIFY-2400-residual-cbf.md` | URP-CBF kernel: one forward-push operator for rank, roam, evict, soak, homeostasis; Phase 0–2 shipped (`unify_turn` live ladder) |
| `UNIFY-2400-phase1-roam-adapter.md` | Phase 1: WORLD roam + docs neighborhood call residual push; STREAM-302 untouched |
| `UNIFY-2400-phase2-homeostasis-ladder.md` | Phase 2: homeostasis reads \(V(r)=\|r\|_1\); `unify_turn` is the live mode ladder |

## Archive

Duplicates kept for provenance only; prefer the canonical files above.

| Archive file | Notes |
|--------------|-------|
| `SPEC-SYMBOTREE-2026-V2-MASTER.duplicate.docx` | Identical content to architecture spec |
| `master-sprint-plan-all-tickets.duplicate.docx` | Identical document text to master sprint plan |

## 19 — Kernel (Phase 52)

| File | Content |
|------|---------|
| `KERNEL-4200-ultimate-catechism-kernel-epic.md` | Epic charter — five catechism tickets |
| `KERNEL-4200-research-integration.md` | Gap analysis vs tip + triage |
| `KERNEL-4200-parking-lot.md` | Total triage for non-five ideas |
| `KERNEL-4201`…`4205-*-notes.md` | Per-ticket acceptance (implemented; hang-off) |

Habit five (Phase 53) lives under `08-ctxpack/CTXPACK-4300-*.md`. Phase 52 stays closed.

Doctrine corpus: `08-ctxpack/CTXPACK-pack-first-catechism-3000.md`.

## 20 — Structural context retrieval (Phase 54)

| File | Epic / ticket | Content |
|------|---------------|---------|
| `CACHE-4400-structural-context-retrieval-epic.md` | `CACHE-4400` | Parent epic: two-key identity vs retrieval; tickets 4401–4405 |
| `CACHE-4400-research-integration.md` | `CACHE-4400` | Gap matrix vs Tree-sitter / AES-GCM / LSH / embeddings note |
| `CACHE-4400-parking-lot.md` | `CACHE-4400` | Refused LSH-as-key, AES-GCM, remote embed |
| `CACHE-4401-identity-vs-retrieval-adr.md` | `CACHE-4401` | ADR D1–D8 (implemented) |
| `CACHE-4402-order-insensitive-near-match.md` | `CACHE-4402` | Retrieval index (implemented) |
| `CACHE-4404-near-reuse-honesty.md` | `CACHE-4404` | `session_pack_reuse=near` (implemented) |
| `CACHE-4403-vault-wrap-session-pack.md` | `CACHE-4403` | Optional ChaCha20 wrap (`not_applicable_in_memory`) |
| `CACHE-4405-embedding-ninth-park.md` | `CACHE-4405` | Vector search parked (not `next_open`) |
| `CACHE-4406-minhash-file-dedup.md` | `CACHE-4406` | File MinHash as retrieval only (not `H_node` / surgery / SQLite PK) |
| `CACHE-4406-file-minhash-schema.json` | `CACHE-4406` | Sketch honesty: `role=retrieval_only`; not identity |
| `CACHE-4406-file-dedup-fixture-corpus.jsonl` | `CACHE-4406` | Near-dup files that are not the same `H_node` |
| `CACHE-4406-minhash-file-dedup-evidence.json` | `CACHE-4406` | Refuse-as-identity; 4303 hit; 4402 near; `|P|==20` |
| `CACHE-4500-gated-completion-epic.md` | `CACHE-4500` | Phase 55: skip-the-call, gated; Package A lock |
| `CACHE-4501-ghost-completion-meter.md` | `CACHE-4501` | Would-be hit log; serve nothing (`gate_pass=false`) |
