# COGARCH-3512 | E3 CRDT Session Merge

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted — implementing  
**Location:** `15-cognitive/`  
**Depends on:** COGARCH-3511 adaptive τ+replay; COGARCH-3507 fleet Phase 0 isolation; COGARCH-3508/3509/3510 live non-regress  
**Invariants preserved:** C1–C8; one `pack_context` tool; `pack_context` off `autonomy-edge`; eviction ≻ clamp; no L5 auto-merge; clinic stays `sandbox_human_merge` / `main_untouched`; no STREAM-302 rewrite / no marker dialect change; ADR D7 eval pin via `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`; CI `policy=fast`; `SYMBOTREE_ADAPTIVE_TAU=0` forces fixed ladder; **3507 cross-tenant merge remains refused**  
**Out of scope:** E6 sticky (3513); E∞ Cov (3514); **online plasticity weight updates (3515 — remains chartered)**; full CLOUD-1607 remote bit-identity (E4); new MCP tools; edge widen; STREAM-302 rewrite

---

## 0. Assumptions

1. **[Master Roadmapper]:** This ships **E3 CRDT (3512) only**. 3513/3514/3515 stay **chartered**. Zero plasticity SGD.
2. **[Systems Architect]:** Reuse `WorldState` / world registry keyed by `world_id`; prefer evolve / H(S) ratchet semantics; `mode=merge` stays inside `pack_context` under budget \(B\) — no second tool.
3. **[Algorithmic Master]:** Merge \(\le O(n\log n)\) over loci/tips; refuse exponential history rewrite / full-corpus rescan; space \(O(n)\) LWW clocks (no \(O(n^2)\) version-vector matrix).
4. **[Out-of-the-Box]:** Constraint \(B\) and the one-tool tax are the product — better multi-client recovery under the same `pack_context`.
5. **[AI/ML]:** This is **state merge**, not plasticity. \(\sigma\) weights are never updated online here (3515).
6. **Charter silent on numeric floors:** assume `clamped_rate=0` happy path; `cross_tenant_leakage=0`; byte-stable \(H(S)\) equality under the stated normal form for CRDT law fixtures.

---

## 1. Problem

COGARCH-3507 shipped Phase 0 **tenant isolation only** (cross-tenant merge refused; same-tenant merge *allowed* as a boolean). Multi-client recovery still required a full re-land or a single-session LWW copy. After 3511 adaptive τ+replay, product sequence requires **E3 commutative session merge** of \(H(S)\) / horizon fragments before sticky atlas (3513) / Cov soak (3514) / plasticity (3515).

---

## 2. Mechanism (named — no metaphor)

### 2.1 Borrowed engineering property

**[Cognitive Neuroscientist / Systems Architect]:** Multi-agent “shared working set” is **not** telepathy. Borrowed property is **conflict-free replicated data types (CRDTs)** — concurrent writers converge without coordination locks, under fail-closed tenant partitions (3507).

### 2.2 Carrier

**[Applied Mathematician]:** Let locus path \(p\) range over a grow-only set \(G\), and let each payload be an LWW-Register \(R_p\) with clock \((\ell, w)\in\mathbb{N}\times\mathrm{Writer}\) under lexicographic total order.

\[
S \;=\; \bigl(G,\; \{R_p\}_{p\in G}\bigr),\qquad
S_a \sqcup S_b \;=\; \bigl(G_a\cup G_b,\; \{R_p^{(a)}\sqcup_{\mathrm{LWW}} R_p^{(b)}\}\bigr)
\]

Derived session digest (not itself a CRDT element):

\[
H(S)=\mathrm{Merkle}\bigl(\mathrm{sort}_p\bigl(p,\,c_p,\,\mathrm{sha256}(\mathrm{body}_p)\bigr)\bigr)
\]

**Laws (proof sketch):** Set-union is commutative, associative, idempotent. LWW \(\max\) on a total order is a join-semilattice (same three laws). Equal-clock ties use a deterministic payload normal form \((\mathrm{sha256}(\mathrm{body}), c, \mathrm{continent})\) so \(A\sqcup B = B\sqcup A\) byte-stable on \(H(S)\). Composition of CRDTs is a CRDT.

**Eviction under \(B\):** local projection dropping lowest value-density loci until \(\|S\|_c\le B\). This is **not** a CRDT remove (no tombstones in this PoC). Peers may reintroduce evicted keys on a later \(\sqcup\) — documented residual risk.

### 2.3 Systems placement

**[Senior Developer]:** `pack_context` gains `mode=merge` (still one tool). Target = `world_id` (must be landed); peers = `focus` / `paths` world_ids. Same-tenant peers fold \(\sqcup\); cross-tenant peers are refused with `cross_tenant_leakage=0` and **no mutation** of the target. Homeostasis state stays with the target (not CRDT-merged) — load controllers are local.

---

## 3. Math claim / complexity

| Step | Bound |
|------|-------|
| Tenant partition | \(O(1)\) / \(O(\|id\|)\) hash |
| Merge two fragments | \(O(n\log n)\) BTreeMap union |
| Merkle \(H(S)\) | \(O(n\log n)\) sort + hash |
| Evict to \(B\) | \(O(n\log n)\) per victim pop worst-case \(O(n^2\log n)\); practice \(n\) small vs \(B\) |
| Space | \(O(n)\) loci + \(O(1)\) clock/locus |
| Version-vector matrix / exponential history | **refused** |
| Full-corpus rescan | **refused** |

**Optimality:** Join-semilattice merge is optimal for *coordination-free convergence* under the stated carrier. It is not optimal for single-writer sessions — plain LWW tip copy is cheaper (see §6).

---

## 4. Metrics / gate

| Metric | Target | How measured |
|--------|--------|----------------|
| Commutativity | \(A\sqcup B = B\sqcup A\) (locus set + \(H(S)\)) | Rust + Python fixture suite |
| Idempotence | \(A\sqcup A = A\) | Rust + Python |
| Associativity | \((A\sqcup B)\sqcup C = A\sqcup(B\sqcup C)\) | Rust + Python small family |
| Isolation | cross-tenant \(\sqcup\) refuse; leakage \(=0\) | Unit + 3507 adversarial suite |
| Budget law | retained \(\le B\); `clamped_rate=0` happy path | Unit eviction + daemon merge |
| Live 3508 | `weight_source` starts with `calibrated:` | Live MCP `land` |
| Live 3509 | `quotient.ticket=COGARCH-3509` or hubs `role`/`aid` | Live MCP `land` |
| Live 3510 | clinic module present on plane checkout | Path / marker probe |
| Live 3511 | `tau_schedule=adaptive` + evolve replay fields | Live MCP land/evolve |
| STREAM dialect | unchanged | Schema / bench markers |
| New MCP tools | 0 | Allowlist / markers |
| Plasticity SGD | absent; 3515 remains `chartered` | Source scan + catalog |
| Catalog | 3512 `implemented`; 3513/3514/3515 `chartered` | `agents/tickets.yaml` |

---

## 5. Falsifiers

- \(A\sqcup B \neq B\sqcup A\) under the stated normal form.
- \(A\sqcup A \neq A\).
- Associativity fails on the fixture family.
- Cross-tenant merge mutates target or `cross_tenant_leakage>0`.
- Happy-path `clamped_rate>0` after merge (eviction skipped).
- Live land under default LOAD stamps `fixed` (3508 regress).
- E2 quotient / `role`/`aid` envelope disappears when rich path fits (3509 regress).
- 3510 clinic module missing; 3511 τ/replay honesty regresses.
- STREAM-302 IntentOp vocabulary changes.
- New MCP tool or `autonomy-edge` gains `pack_context`.
- Plasticity weight-update / SGD code lands; 3515/3513/3514 flipped off `chartered`.

---

## 6. Stress-test

- **Breaks:** Grow-only G-Set cannot forget; without tombstones, “delete locus” is impossible — eviction is local only.
- **Scales badly:** Unbounded union under tiny \(B\) → heavy eviction; monitor Cov honesty.
- **Dumb wins:** Single-session LWW tip copy / “just use session A” beats full CRDT when only one writer is live — \(O(1)\) vs \(O(n\log n)\).
- **Concurrent evolve races:** Two clients evolve the same `world_id` without merge still race; merge is for *distinct* peer world_ids.
- **Tenant-prefix spoofing:** CRDT trusts `world_id` spelling; authz must bind tenant outside this layer.
- **σ tint nondeterminism:** Eval pins `policy=fast` + `LOAD=0` (+ `ADAPTIVE_TAU=0` when fixed ladder required).

---

## 7. Residual risks

1. **Tombstone growth** — deferred; G-Set grow-only in this PoC.
2. **Concurrent evolve races** on one world_id before merge.
3. **Tenant-prefix spoofing** — requires transport/authz, not CRDT math.
4. **\(B\) starvation after union** — mitigated by `evict_to_budget`; watch coverage.
5. **Merge nondeterminism under σ tint** — pin `policy=fast` / `LOAD=0` for eval.

---

## 8. Guarded online plasticity (3515) — still chartered

**Product ask (binding):** remains approved but **chartered only**. Sequence: 3512→3513→3514→**3515**. Zero plasticity SGD in this PR.

---

## 9. Roadmap (buildable)

| Phase | Build | Deps | Math claim | Metric | Gate |
|------:|-------|------|------------|--------|------|
| **3512 (this)** | E3 CRDT merge + ADR/KPI | 3511 + 3507 | CRDT laws; \(O(n\log n)\); leak=0 | evidence JSON | tests + draft PR |
| 3513 | E6 sticky atlas | 3512+E4 | blast radius | fleet KPI | sticky host |
| 3514 | E∞ Cov soak | prior | Cov→1 under B | soak | honesty laws |
| **3515** | Guarded online plasticity | 3514 + product ask | SGD stability + Cal gate | Cal gate + LOAD=0 pin | refuse silent drift |

**Falsifiers for final phase:** see §5 and 3515 charter.
