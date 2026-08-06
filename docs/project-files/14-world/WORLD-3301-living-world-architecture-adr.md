# WORLD-3301 | Architecture ADR — Living World Field + KPI Contracts

**Type:** Architecture Decision Record (ADR)  
**Status:** Pending  
**Epic:** WORLD-3300  
**Priority:** 135  
**Depends on:** CTXPACK-1801..1804, CTXPACK-2002, CLOUD-1601  

---

## 1. Intent

Freeze the Living World Field architecture for evolving `pack_context` **before
any daemon rewrite**. Encode optimized KPI contracts from real-repo measurement
and the ultimate epoch map (E0–E∞).

## 2. Decisions

### D1 — One tool, new modes (not a new tool)

Extend `pack_context` argument surface:

```text
mode ∈ {comprehend, edit, land, roam, travel, probe, quest, evolve}
```

`comprehend`/`edit` remain backward compatible. No `pack_repo_context`.

### D2 — World state

\[
W_t=(G_t,\mathcal{A}_t,\kappa,\Phi,\alpha,\sigma,\pi,u,S_t,H(S_t),\mathcal{K}_t)
\]

Horizon constraint \(\sum_{v\in S}c_v\le B\).

### D3 — KPI contracts (DoD floors)

| KPI | Floor |
|-----|------:|
| LAND*/B | ≤ 0.35 |
| hub_stream_cov @ LAND* | ≥ 0.45 |
| Mean Travel* tokens | ≤ 120 |
| Mean η (dump/travel) | ≥ 10 |
| Session reduction vs raw (12-turn envelope) | ≥ 0.5531 (beat 0.4931) |
| Break-even turn | ≤ 3 |
| clamped / context_loss on 2002 corpus | 0 |

### D4 — Ultimate epochs E1–E∞ remain product-gated

Documented in WORLD-3300 §2; this ticket must list them and forbid silent
execution inside 3301.

### D5 — Edge / allowlist

`pack_context` stays off `autonomy-edge`. No `SYMBOTREE_ALLOW_TOOLS=all` on
public Cloud Run.

## 3. Non-goals

- Daemon implementation (3302+)  
- STREAM-302 PageRank reopen  
- L5 auto-merge  
- CLOUD-1607 impl (cite only)

## 4. Acceptance

- [ ] ADR committed under `docs/project-files/14-world/`
- [ ] Modes, C1–C8, KPI table, epoch map explicit
- [ ] Catalog marks WORLD-3301 implemented; `next_open(27)` → WORLD-3302
- [ ] No production code change required beyond catalog/docs
- [ ] Agent that authors the ADR used Symbotree MCP **strictly** for any
      packable source inspection (`pack_context` / `query_ast_node` on private
      `autonomy` plane; R1–R7). Notes cite MCP usage.

## 5. References

- `WORLD-3300-living-world-pack-context.md`
- `CTXPACK-2002-real-repo-report.json`
- `CTXPACK-1802-session-report.json`
