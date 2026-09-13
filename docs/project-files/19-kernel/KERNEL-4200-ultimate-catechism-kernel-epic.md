# KERNEL-4200 | Ultimate Catechism Kernel (Phase 52)

**Status:** arrived (KERNEL-4201/4202/4203/4204/4205 implemented; suite \(\mathcal{K}\) K1–K5 hold; parking-lot items stay parked — no sixth child)  
**Epic id:** KERNEL-4200  
**Catalog phase:** 52  
**Parent lineage:** CTXPACK-1800 → AGENT-3700 → WORLD-4000 → **this epic turns pack-first doctrine into kernel physics**  
**Doctrine source:** [`../08-ctxpack/CTXPACK-pack-first-catechism-3000.md`](../08-ctxpack/CTXPACK-pack-first-catechism-3000.md) (6×500 answers)  
**Tattoo:** Bytes only at the splice, structure everywhere else.  
**Out of scope by default:** public `autonomy-edge` widen; `SYMBOTREE_ALLOW_TOOLS=all` on public; sixth ticket in this release; STREAM math rewrites; silent maturity overwrite; claiming omniscience / full-repo pack

---

## 0. Council verdict (architect)

The Answer sheet is not a feature wishlist. Sets 1–6 converge on one law: **pay entropy once, receipt every drop, refuse fiction**. Set 5 §496 freezes the only legal ship list for this release window.

| Lens | Verdict |
|------|---------|
| Systems Architect | Five typed invariants beat fifty playbooks. Kernel types > agent hope. |
| Fluency / J | \(J=T+50S+200E\). Memoized parse and digest identity collapse S; structured refuse collapses E. |
| Security | `Bound_path_private` + `public_bin_no_mutator` close path-injection and misconfigured apply. |
| QA | Each ticket ships a before/after soak; CI reds on regression; weekly JSON, not adjectives. |
| Product | Parking lot is total triage (§497). Ideas outside the five are parked or red-grepped — never “also this sprint.” |

---

## 1. North star (falsifiable)

Phase 52 is **arrived** iff suite \(\mathcal{K}\) satisfies:

| # | Invariant | Metric / target |
|---|-----------|-----------------|
| K1 | One parse per epoch | `parse_count==1` per `(file, contract, epoch)`; memo elsewhere; CI red on >1 |
| K2 | BoundPath privacy | Apply-family MCP has **no** path string field; `BoundPath` only from epoch list; string→path fails at compile |
| K3 | Public bin no mutator | `nm` on public edge binary shows **zero** mutator symbols; `SYMBOTREE_ALLOW_TOOLS=all` cannot apply |
| K4 | Error id table 20 | Exactly 20 frozen `refuse_code` ids, each with one soak; enum↔soak table CI lockstep |
| K5 | Digest id required | Every reply carries one `digest_id`; control-plane fields paid once via `get_session`; schema bump fails first mismatch |

**FAIL if:** a sixth ticket merges into Phase 52; edge allowlist widens; maturity pin rewritten to pass a soak; or any ticket ships without its before/after soak.

---

## 2. The five tickets (Set 5 §496 / §498)

| Id | Catechism name | Before → After (one line) |
|----|----------------|---------------------------|
| KERNEL-4201 | `one_parse_per_epoch` | same file/contract re-parses per tool → `parse_count=1` per `(file,contract,epoch)` |
| KERNEL-4202 | `bound_path_private` | apply tools accept/build path strings → `BoundPath` in-kernel only; MCP apply has no path field |
| KERNEL-4203 | `public_bin_no_mutator` | public apply blocked by allowlist config → `nm` zero mutators; env override cannot apply |
| KERNEL-4204 | `error_id_table_20` | per-tool prose errors → 20 frozen ids + soaks; CI if enum≠table |
| KERNEL-4205 | `digest_id_required` | every reply repeats session fields → one `digest_id`; `get_session` pays control plane once |

Ship order (agent-loop track, §485–486): **4201 → 4202 → 4204 → 4205 → 4203** (plane track last; 4203 is compile-out / edge).

---

## 3. Research gap vs tip (2026-09-13)

| Catechism demand | Tip today | Gap |
|------------------|-----------|-----|
| Epoch-scoped parse memo | Warm hash skips on `query_ast_node` / pack; no `parse_count` epoch KPI | Need epoch object + counter + CI |
| BoundPath type | Paths are `String`/`PathBuf` on apply/surgery MCP | Need newtype + schema delete of path field |
| Public mutator absence | `AUTONOMY_EDGE` denylist + allowlist tests; symbols still linked | Need link-time / `nm` gate, not only runtime deny |
| 20 error ids | `structured_refuse.rs` has LIVE-* codes; not a frozen table of 20 with soak lockstep | Enumerate, freeze, soak-bind |
| digest_id | `content_root_hash` / session accounting exist; not one mandatory reply `digest_id` | Wire required field + get_session amortize |
| Set 1 habit five (histogram, first-tool, pack-reuse, raw refuse, cost echo) | Partial (raw_tokens, R1 rules, probe) | **Parking** — see parking lot |

---

## 4. LangGraph integration

Catalog: `agents/tickets.yaml` Phase 52.  
Successor prefix: `KERNEL-42` in `catalog.py` `SUCCESSOR_NEXT_OPEN_PREFIXES`.  
Validate node: `kernel_catechism_validate.py` (structural / catalog / doctrine presence).  
Orchestrator: load → `next_open(52)` → KERNEL-4201 until implemented.

No new MCP tool (`mcp_tools_new=0`). Private plane only.

---

## 5. Non-goals / hard refuses

- Sixth ticket in Phase 52
- Widening public Cloud Run edge
- STREAM PageRank / threshold math changes “to make KPIs green”
- Parking-lot items promoted without a yellow KPI
- Regenerating source from markers (fabrication class)

---

## 6. Child docs

| Doc | Role |
|-----|------|
| [KERNEL-4200-research-integration.md](./KERNEL-4200-research-integration.md) | Gap analysis + idea triage |
| [KERNEL-4200-parking-lot.md](./KERNEL-4200-parking-lot.md) | Total triage for non-five ideas |
| KERNEL-4201..4205 `*-notes.md` | Per-ticket design + acceptance |
| [KERNEL-4200-charter-evidence.json](./KERNEL-4200-charter-evidence.json) | Catalog / doctrine presence evidence |
