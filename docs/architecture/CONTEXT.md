# Symbotree architecture context

**Document:** SPEC-SYMBOTREE-2026-V2-MASTER  
**Execution order:** EPIC-000 (Phases 1–5, complete) → AUTONOMY-1500 (Phase 6)

## Pipeline

```
RAW SOURCE
  → Multi-grammar Tree-sitter parser
  → SQLite AST node hash cache (H_node, secret masking)
  → Thresholded symbol ranking stream
  → Neuro-symbolic engine (LLM intent + Z3 gatekeeping)
  → Local AST surgery decoder
  → Optional bpftime / eBPF instrumentation
```

## Pillars

1. Context prefill penalty reduction (compressed rank streams)
2. Deterministic syntax decoupling (LLM emits intent only)
3. Granular AST cache invalidation
4. Local secret masking before egress

## Repo map (Phase 1 bootstrap)

| Path | Role |
|------|------|
| `crates/symbotree-parser` | PARSER-100 baseline |
| `crates/symbotree-cache` | CACHE-200 baseline |
| `crates/symbotree-cli` | CLI-1101 baseline |
| `python/symbotree_orchestrator` | LangGraph ticket planner/executor |
| `agents/tickets.yaml` | Machine-readable roadmap |
| `.devcontainer/` | SETUP-001 |
| `.github/workflows/` | CI-1000 |

## Universal restore prompt

Load the Symbotree master architectural context: multi-grammar Tree-sitter frontend, SQLite AST caching, thresholded symbol ranking, eBPF dynamic analysis, autonomous multi-pass editing, domain adaptations (quant, security), and neuro-symbolic SMT integration. EPIC-000 Phases 1–5 are complete; continue from AUTONOMY-1500 (deploy soak → Cursor MCP/API → component-wise self-heal/optimize, including bugs).
