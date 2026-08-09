# COGARCH-3521 | Element-wise float CRDT plastic merge (same-tenant; clip-bounded)

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted — implemented (PoC)  
**Location:** `15-cognitive/`  
**Depends on:** COGARCH-3520 session FS-RPC stitch; COGARCH-3518–3519 sync transports; COGARCH-3517 durable plastic; COGARCH-3508 calibrated maturity `ee35f1f…`; 3509–3516 honesty non-regress  
**Invariants preserved:** C1–C8; one `pack_context` tool; `pack_context` off `autonomy-edge`; eviction ≻ clamp; no L5 auto-merge; clinic stays `sandbox_human_merge` / `main_untouched`; no STREAM-302 rewrite; ADR D7 eval pin via `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`; CI `policy=fast`; **fail-closed plasticity default**; **3507 cross-tenant refuse**; **3515–3520 honesty non-regress**; **zero silent maturity FS mutation**  
**Out of scope:** new MCP tools / new `pack_context` modes; public-edge mutators; L5 auto-merge; offline maturity retrain / new calibrated pin; CI default enablement of PLASTICITY / DURABLE_WRITE / PROMOTE_AUTHORIZE / SYNC_* / WORKSPACE_SESSION / **PLASTIC_CRDT**

---

## 0. Assumptions

1. **[Master Roadmapper]:** Ships **3521 only** — element-wise float CRDT plastic merge + clip + honesty on top of 3518–3520 transports. Maturity retrain remains a separate ticket.
2. **[Systems Architect]:** Keep shared_fs / peer_path / plane_split_rpc / session_fs_rpc as **delivery paths**; CRDT is an opt-in merge rule (`SYMBOTREE_PLASTIC_CRDT=1`), not a new transport or MCP mutator.
3. **[Senior Developer]:** Maturity loader in `ontology.rs` remains sole maturity authority; CRDT never writes the maturity filename.
4. **[Algorithmic Master]:** Merge \(O(d)\) with \(d=40\); payload stays adapter-sized (≪ CLOUD-1609 \(B\le 32000\)).
5. **[AI/ML]:** Plastic adapter remains a **separate checkpoint** from calibrated maturity (3508). Eval stays frozen under `LOAD=0` / `PLASTICITY=0`. Avoid catastrophic forgetting of peer-unique coordinates that whole-artifact LWW discards under equal `updates_applied`.
6. **[Cognitive Neuroscientist]:** Element-wise merge ≈ **systems consolidation with conflict resolution** (preserve distributed locus updates), not winner-take-all overwrite of the whole adapter. Homeostatic box \(\Pi_{\mathcal{C}}\) still holds after merge. Attention as scarce resource ⇒ merge only \(d=40\).
7. **[Out-of-the-Box]:** Constraint is the feature — CRDT pin off keeps exact 3518–3520 whole-artifact LWW (never silent hybrid).
8. **Product ask:** 3520 ADR residual froze float CRDT as next; human unlock for 3517 durable pins still in force (`human_unlock_3517` + `human_unlock_continuity_3521`; ticket refs #203–#210).

---

## 1. Problem

3518–3520 sync divergent \(A_{\mathrm{plastic}}\) with **whole-artifact LWW** (global `updates_applied`, then `content_hash`). When two same-tenant hosts each update **disjoint coordinates** with the same global counter, LWW discards one host’s entire adapter — catastrophic forgetting of peer locus updates.

Need an opt-in **element-wise float CRDT** that:
- preserves peer-unique coordinate updates,
- re-applies box clip \(\Pi_{\mathcal{C}}\) so \(\|w-w_0\|_\infty\le\varepsilon\),
- stays hash-audited and maturity-safe,
- fails closed under default CI pins,
- does not invent a new MCP tool/mode.

---

## 2. Mechanism (named — no metaphor)

### 2.1 Biological / ML borrows → engineering properties

| Borrow | Mechanism | Engineering property |
|--------|-----------|----------------------|
| Systems consolidation with conflict resolution | Per-coordinate LWW-Register join | Preserve distributed locus updates |
| Homeostatic synaptic scaling | Box clip \(\Pi_{\mathcal{C}}\) after join | \(\|w-w_0\|_\infty\le\varepsilon\) post-merge |
| Attention as scarce resource | Merge only \(d=40\) adapter | Never broadcast maturity corpus |
| LoRA/adapter checkpoint | Separate file from base prior | Plastic path ≠ maturity path |
| Catastrophic forgetting guard | `prior_hash` must match maturity | Stale adapter after rotate → fail closed |
| Eval freeze | `LOAD=0` / `PLASTICITY=0` / CRDT default off | No sync/CRDT under CI pins |

### 2.2 Chosen rule (justified)

**[Algorithmic Master] + [Applied Mathematician]:** Prefer **per-coordinate LWW-Register** over avg+clip or signed max-abs:

State per coordinate \(i\): \((c_i, w_i)\in\mathbb{N}\times\mathbb{R}\) with clock vector `coord_updates[0..d)`.

\[
(c_a,w_a)\sqcup(c_b,w_b)=
\begin{cases}
(c_a,w_a) & c_a>c_b\\
(c_b,w_b) & c_b>c_a\\
(c_a,\mathrm{bitsmax}(w_a,w_b)) & c_a=c_b
\end{cases}
\]

Then \(w'\leftarrow\Pi_{\mathcal{C}}(w)\) around prior \(w_0\) with \(\varepsilon=0.25\).

**Why this rule:**
1. Forms a **join-semilattice** per coordinate under the total order \((c,w)\ge(c',w')\iff c>c'\lor(c=c'\land\mathrm{bits}(w)\ge\mathrm{bits}(w'))\) ⇒ commutative, associative, idempotent.
2. **Proof sketch (clip):** if both inputs satisfy \(\|w-w_0\|_\infty\le\varepsilon\), then each \(w'_i\in\{w^{(a)}_i,w^{(b)}_i\}\subseteq[w_{0,i}-\varepsilon,w_{0,i}+\varepsilon]\), so the join stays in \(\mathcal{C}\) and clip is identity.
3. **Complexity:** \(O(d)\) time / \(O(d)\) space for clocks; \(d=40\). No full-corpus rescan.
4. **vs avg+clip:** average is not a semilattice join on \(\mathbb{R}\) without extra meta; over-smooths specialization. **Refused.**
5. **vs signed max-abs:** biases toward \(+\infty\) / destroys sign semantics. **Refused.**
6. **Legacy artifacts** without `coord_updates`: synthesize clocks — touched coords (\(\neq w_0\)) inherit `updates_applied`, untouched stay \(0\).

**Pin:** `SYMBOTREE_PLASTIC_CRDT=1` (never CI default). Pin off ⇒ whole-artifact LWW unchanged.

### 2.3 Honesty envelope field adds (not a new mode)

- keep `sync_ticket=COGARCH-3518`, `remote_ticket=COGARCH-3519`, `stitch_ticket=COGARCH-3520`
- add `crdt_ticket=COGARCH-3521`
- `sync_mode` may include `"crdt_ew"` | existing modes | `"refused"` | `"inactive"`
- `crdt_applied`, `crdt_rule` (`lww_per_coord` | `inactive` | `refused` | `identical_noop` | `peer_only_noop` | `pin_off`)
- `crdt_coords_merged`, `crdt_clip_ok`
- keep 3515–3520 fields; `maturity_fs_mutated=false` always; `mcp_tools_new=0`

### 2.4 Phase 0 — unlock continuity

| Pin | Authorized value | Meaning |
|-----|------------------|---------|
| `SYMBOTREE_SIGMA_WEIGHTS_LOAD` | ≠0 | Cal path armed |
| `SYMBOTREE_PLASTICITY` | 1 | Overlay / tint / durable / sync armed |
| `SYMBOTREE_PLASTIC_DURABLE_WRITE` | 1 | Persist plastic artifact |
| `SYMBOTREE_PLASTIC_PROMOTE_AUTHORIZE` | 1 | `promote_ready=true` on **plastic** only |
| `SYMBOTREE_PLASTIC_CRDT` | 1 | Element-wise CRDT merge (3521) |
| `SYMBOTREE_PLASTIC_SYNC_RPC` / `SYNC_PEER` / `WORKSPACE_SESSION` / `FS_IDENTITY` | as 3518–3520 | Delivery transports |

**Still forbidden:** overwrite maturity; treat promote/CRDT as maturity retrain; CI default enablement.

Evidence: `human_unlock_3517` + `human_unlock_continuity_3521` (refs #203–#210).

---

## 3. Math claim / complexity

| Step | Bound |
|------|-------|
| Gate checks (LOAD/PLASTICITY/Cal/tenant/CRDT pin) | \(O(1)\) |
| Element-wise LWW join \(d=40\) | \(O(d)=O(1)\) |
| Box clip \(\Pi_{\mathcal{C}}\) | \(O(d)\) |
| content_hash verify + optional persist | \(O(d)\) |
| Session transport (if used) \(B\le 32000\) | \(O(B)\) |
| Full-corpus / maturity rescan | **refused** |

**Algebra claim:** per-coordinate LWW-Register is a join-semilattice (CAI). Clip is identity on merges of box-valid adapters. **Non-claims:** avg merge; unbounded float CRDT without clocks; commutativity of “approximate” merges without the stated rule.

---

## 4. Metrics / acceptance

| Metric | Target | How measured |
|--------|--------|--------------|
| Silent maturity drift | **0** | content_hash `ee35f1f…` + sha256 `4e7891be…` across lands / merge paths |
| Sync/CRDT under default CI pins | **0** | `sync_applied=false`, `crdt_applied=false`, `durable_written=false` |
| Cross-tenant merge | **0** | adversarial suite |
| Cal bypass merge/load | **0** | adversarial suite |
| Edge mutator | **0** | allowlist byte-stable; `mcp_tools_new=0` |
| Weight explosion | \(\|w-w_0\|_\infty\le\varepsilon\) | unit + merge reload |
| Fake CRDT algebra claims | **0** | unit proofs match `lww_per_coord` |
| Peer-unique coords preserved | both sides kept under disjoint clocks | unit vs LWW baseline |
| Non-regress 3508–3520 | envelopes present | live land/roam/evolve |

---

## 5. Phased roadmap

### Phase 0 — Unlock continuity + baselines (gate)
- Live private-plane default-pin land: Cal `ee35f1f…`, tickets 3515–3520 present, fail-closed, `e4_fs_stitch=absent_single_host_poc`, maturity sha256 `4e7891be…`
- Record unlock continuity (#209/#210)
- **Gate:** default-pin fail-closed + maturity bytes unchanged

### Phase 1 — Pure CRDT algebra + clip (PoC core)
- Implement `elementwise_lww_merge` + `coord_updates` on plastic artifact
- Unit: CAI laws; peer-unique coords; clip invariant
- **Gate:** laws green; LWW pin-off non-regress

### Phase 2 — Wire into 3518–3520 install path + honesty
- `install_peer_sync` branches on `SYMBOTREE_PLASTIC_CRDT`
- Envelope fields `crdt_*`; mcp schema text mentions 3521 (no new tool/mode)
- **Gate:** Rust plasticity suite green; `mcp_tools_new=0`

### Phase 3 — Python harness + evidence + catalog
- `elementwise_float_crdt_plastic_merge.py` + tests; ADR + evidence JSON; catalog `implemented`
- **Gate:** pytest harness green; maturity restore fixtures green

### Phase N (final falsifiable end-state)
- **Achieved if:** same-tenant divergent adapters merge element-wise under CRDT pin; clip holds; maturity sha256 unchanged; default pins fail-closed; edge inventory unchanged; algebra unit proofs match documented rule.
- **Not achieved if:** silent maturity overwrite; Cal bypass; edge mutator; CI default CRDT; cross-tenant merge; commutativity claimed without proof; LWW behavior changes with CRDT pin off; clip broken after merge.

---

## 6. Stress-test (where this hurts)

1. **Oscillation / clock skew:** rapid alternate updates on the same coordinate with racing clocks can flip the winner each cycle — LWW-Register does not converge to a “mean”; it converges to the latest clock. Mitigation: homeostatic clip still bounds magnitude; ops should not thrash the same coord from both hosts without coordination.
2. **Over-smoothing alternative:** avg+clip would destroy useful specialization faster than LWW-per-coord; we refuse avg.
3. **Unbounded meta growth:** clocks are `u64` per coord (\(O(d)\) fixed); no append-only op log.
4. **Algebra mismatch vs transports:** session_fs_rpc / shared_fs only *deliver* bytes; CRDT runs after hash-audited load. Bit-identical paths skip CRDT (`identical_noop`).
5. **Simpler baseline that beats CRDT:** frozen `PLASTICITY=0` (eval determinism) or 3520 session_fs_rpc + whole-artifact LWW when hosts are not concurrently editing disjoint coords.

---

## 7. Residual after 3521

- Offline maturity retrain / new calibrated pin (`ee35f1f…` → new hash) — **separate ticket**
- True multi-host soak / second-host redeploy residual
- L5 auto-merge to `main` — **still refused**
