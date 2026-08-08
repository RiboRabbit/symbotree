# COGARCH-3513 | E6 Sticky Atlas (single-host PoC)

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted — implementing  
**Location:** `15-cognitive/`  
**Depends on:** COGARCH-3512 E3 CRDT; COGARCH-3507 fleet Phase 0 isolation; COGARCH-3508/3509/3510/3511 live non-regress  
**Invariants preserved:** C1–C8; one `pack_context` tool; `pack_context` off `autonomy-edge`; eviction ≻ clamp; no L5 auto-merge; clinic stays `sandbox_human_merge` / `main_untouched`; no STREAM-302 rewrite / no marker dialect change; ADR D7 eval pin via `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`; CI `policy=fast`; `SYMBOTREE_ADAPTIVE_TAU=0` forces fixed ladder; **3507 cross-tenant sticky attach remains refused**; **3512 CRDT laws non-regress**  
**Out of scope:** E∞ Cov (3514); **online plasticity weight updates (3515 — remains chartered)**; full CLOUD-1607 remote bit-identity (E4) beyond host-id stub; new MCP tools; edge widen; STREAM-302 rewrite

---

## 0. Assumptions

1. **[Master Roadmapper]:** This ships **E6 sticky atlas (3513) only**. 3514/3515 stay **chartered**. Zero plasticity SGD.
2. **[Systems Architect]:** E4 CLOUD-1607 full remote bit-identity stitch is **absent**. Sticky PoC is **single-host**: affinity \(\pi\) maps to in-process `host_id` (default `local`, override `SYMBOTREE_STICKY_HOST_ID`). Do not pretend remote bit-identity.
3. **[Senior Developer]:** Sticky is a **land envelope** (`focus=["sticky:<world_id>", …]`), not a new MCP mode/tool. Reuse `WorldState` registry + 3512 pins for same-tenant peers.
4. **[Algorithmic Master]:** Sticky attach / rehydrate \(\le O(n\log n)\) over hubs; pin space \(O(n)\) with `MAX_PIN_HUBS=64`; refuse full-corpus rescan / exponential host gossip.
5. **[AI/ML]:** This is **atlas affinity / retrieval reuse**, not plasticity. \(\sigma\) weights are never updated online here (3515).
6. **[Out-of-the-Box]:** Constraint \(B\) and the one-tool tax are the product — better reuse under the same `pack_context`.
7. **Charter silent on numeric floors:** propose `sticky_reuse ≥ 0.25`, `cross_tenant_leakage=0`, `clamped_rate=0` happy path; blast-radius kind = **continent**.

---

## 1. Problem

After E3 CRDT (3512), same-tenant peers can \(\sqcup\) horizons, but repeated land/roam still cold-discovers hubs without **host affinity**. Fleet charter E6 requires sticky-host shared atlas with an explicit **blast-radius** bound so a pin cannot pull arbitrary foreign loci under \(B\).

---

## 2. Mechanism (named — no metaphor)

### 2.1 Borrowed engineering property

**[Cognitive Neuroscientist / Systems Architect]:** Multi-host “shared atlas” is **not** telepathy. Borrowed property is **sticky session/host affinity** (consistent pin / lease) so repeated land hits the same retained atlas shard under budget \(B\), with blast-radius \(R\) capping how far a sticky pin can pull loci.

### 2.2 Affinity + blast radius

**[Applied Mathematician]:** Let

\[
\pi(w)=\mathrm{sha256}(\mathrm{tenant}(w)\,\|\,\mathrm{host}\,\|\,w)[0{:}8],\qquad
R=\mathrm{continents}(\mathrm{pin}).
\]

Sticky rehydrate admits hub \(h\) iff \(\mathrm{continent}(h)\in R\). Reuse:

\[
\rho=\frac{|P\cap H|}{|P|}
\]

where \(P\) = prior pin hub paths, \(H\) = retained hub paths after Evict\(_B\). Target \(\rho\ge 0.25\).

**Proof sketch (reuse lift vs cold):** Cold land with empty pin has \(\rho=0\) by definition of \(P=\emptyset\) on the attach path. When \(|P|\ge 1\) and sticky injects \(P\cap R\) before Evict\(_B\), if at least a \(\lceil 0.25|P|\rceil\) subset survives budget (true whenever \(\sum_{h\in P}\mathrm{tokens}(h)\le B\) or denser sticky hubs outrank cold fillers), \(\rho\ge 0.25\). Under tight \(B\), eviction may drop below floor — falsifier; measure in suite with operable land budgets.

### 2.3 Systems placement

**[Senior Developer]:** On every successful `land`, pin retained hubs under \(\pi\). If `focus` contains `sticky:<source_world_id>`, attempt attach: same-tenant + same-host required; inject admitted hubs; Evict\(_B\); emit `sticky` envelope. Cross-tenant → refuse attach (cold land may still succeed); `cross_tenant_leakage=0`.

---

## 3. Math claim / complexity

| Step | Bound |
|------|-------|
| Affinity key | \(O(\|id\|)\) hash |
| Pin refresh | \(O(n\log n)\) density sort + cap |
| Blast filter | \(O(n\log n)\) sort |
| Attach + inject | \(O(n\log n)\) |
| Evict to \(B\) | \(O(n\log n)\) per victim pop |
| Space | \(O(n)\) hubs/pin, \(\le 64\) |
| Full-corpus rescan / host gossip | **refused** |

---

## 4. Metrics / gate

| Metric | Target | How measured |
|--------|--------|----------------|
| Sticky reuse | \(\rho\ge 0.25\) | Rust + Python suite; land envelope |
| Blast radius | no locus outside continent \(R\) | filter unit + polluted-pin fixture |
| Isolation | cross-tenant sticky refuse; leakage \(=0\) | Unit + 3507 adversarial |
| Host affinity | host mismatch refuse | Env `SYMBOTREE_STICKY_HOST_ID` fixture |
| Budget law | retained \(\le B\); `clamped_rate=0` | Land sticky path |
| Live 3508–3512 | calibrated / E2 / clinic / τ / merge non-regress | Live MCP smoke |
| STREAM dialect | unchanged | Schema / bench markers |
| New MCP tools | 0 | Allowlist / markers |
| Plasticity SGD | absent; 3515 `chartered` | Source scan + catalog |
| Catalog | 3513 `implemented`; 3514/3515 `chartered` | `agents/tickets.yaml` |

---

## 5. Falsifiers

- Sticky reuse \(\rho < 0.25\) on operable land budget with non-empty same-tenant pin.
- Sticky admit pulls a hub whose continent \(\notin R\).
- Cross-tenant sticky attach mutates target with foreign loci or `cross_tenant_leakage>0`.
- Happy-path `clamped_rate>0` after sticky inject (eviction skipped).
- Live land under default LOAD stamps `fixed` (3508 regress).
- E2 / 3510 / 3511 / 3512 envelopes regress.
- STREAM-302 IntentOp vocabulary changes.
- New MCP tool or `autonomy-edge` gains `pack_context`.
- Plasticity weight-update / SGD code lands; 3514/3515 flipped off `chartered`.

---

## 6. Stress-test

- **Breaks:** Lease/host_id flip mid-session → attach refuses; continent \(R\) underestimates if unrelated trees share continent ids.
- **Scales badly:** Unbounded pins without `MAX_PIN_HUBS`; multi-host without E4 cannot prove remote FS bit-identity.
- **Dumb wins:** Cold land / single-session copy when corpus is tiny or pin empty — no affinity table tax.
- **Tenant-prefix spoofing:** Sticky trusts `world_id` spelling; authz must bind tenant outside this layer.
- **σ tint nondeterminism:** Eval pins `policy=fast` + `LOAD=0` (+ `ADAPTIVE_TAU=0` when fixed ladder required).

---

## 7. Residual risks

1. Sticky lease expiry races (gen bump without distributed fencing).
2. Blast-radius underestimation (continent-only PoC).
3. Tenant-prefix spoofing — requires transport/authz.
4. \(B\) starvation after sticky union — mitigated by Evict\(_B\).
5. Affinity nondeterminism under σ tint — pin `policy=fast` / `LOAD=0`.
6. **E4 absence** — single-host PoC only; do not claim remote sticky identity.

---

## 8. Guarded online plasticity (3515) — still chartered

**Product ask (binding):** remains approved but **chartered only**. Sequence: 3513→3514→**3515**. Zero plasticity SGD in this PR.

---

## 9. Roadmap (buildable)

| Phase | Build | Deps | Math claim | Metric | Gate |
|------:|-------|------|------------|--------|------|
| **3513 (this)** | E6 sticky pin+R + ADR/KPI | 3512 (+ E4 stub) | \(\rho\ge0.25\); leak=0; \(O(n\log n)\) | evidence JSON | tests + draft PR |
| 3514 | E∞ Cov soak | prior | Cov→1 under B | soak | honesty laws |
| **3515** | Guarded online plasticity | 3514 + product ask | SGD stability + Cal gate | Cal gate + LOAD=0 pin | refuse silent drift |

**Falsifiers for final phase:** see §5 and 3515 charter.
