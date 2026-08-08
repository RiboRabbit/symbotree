# COGARCH-3518 | E4-gated multi-host plastic sync (same-tenant; hash-audited)

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted — implementing  
**Location:** `15-cognitive/`  
**Depends on:** COGARCH-3517 durable plastic artifact; CLOUD-1607 `fs_identity` (local|plane_split|session); COGARCH-3512 tenant partition; COGARCH-3508 calibrated maturity `ee35f1f…`; 3509–3516 honesty non-regress  
**Invariants preserved:** C1–C8; one `pack_context` tool; `pack_context` off `autonomy-edge`; eviction ≻ clamp; no L5 auto-merge; clinic stays `sandbox_human_merge` / `main_untouched`; no STREAM-302 rewrite; ADR D7 eval pin via `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`; CI `policy=fast`; **fail-closed plasticity default**; **3507 cross-tenant refuse**; **3515–3517 honesty non-regress**; **zero silent maturity FS mutation**  
**Out of scope:** new MCP tools / new `pack_context` modes; public-edge mutators; L5 auto-merge; offline maturity retrain / new calibrated pin; claiming remote `plane_split` bit-identity without peer/shared path proof; CI default enablement of PLASTICITY / DURABLE_WRITE / PROMOTE_AUTHORIZE / SYNC_PEER

---

## 0. Assumptions

1. **[Master Roadmapper]:** Ships **3518 only** — multi-host sync of the 3517 plastic adapter. Maturity retrain is a separate ticket.
2. **[Systems Architect]:** Sync honesty rides the existing `plasticity` envelope — **no new MCP tool, no new mode enum**.
3. **[Senior Developer]:** Maturity loader in `ontology.rs` remains sole maturity authority; sync never writes maturity filename.
4. **[Algorithmic Master]:** Sync/merge \(O(d)\) with \(d=40\); hash compare before rewrite; no full-corpus rescan.
5. **[AI/ML]:** Plastic adapter remains a **separate checkpoint** from calibrated maturity (3508). Eval stays frozen under `LOAD=0` / `PLASTICITY=0`.
6. **[Cognitive Neuroscientist]:** Multi-host sync ≈ inter-locus consolidation of plastic LTM, not WM overwrite of the calibrated prior. Homeostatic box \(\Pi_{\mathcal{C}}\) remains invariant after sync/merge/reload.
7. **[Out-of-the-Box]:** Constraint is the feature — E4/`fs_identity` gates refuse silent remote bit-identity claims; shared_fs is the honest co-located PoC.
8. **Product ask:** 3517 ADR residual froze E4-gated multi-host plastic sync as next; human unlock for 3517 durable pins already granted (adapter-only).

---

## 1. Problem

3517 persists \(A_{\mathrm{plastic}}\) on one host. Same-tenant sessions / hosts that share a workspace FS identity story need to load a **bit-identical or LWW-merged** plastic checkpoint under Cal + LOAD + PLASTICITY gates, with full honesty, fail-closed defaults, **zero silent maturity FS mutation**, and **no public-edge widen**.

---

## 2. Mechanism (named — no metaphor)

### 2.1 Biological / ML borrows → engineering properties

| Borrow | Mechanism | Engineering property |
|--------|-----------|----------------------|
| Inter-locus consolidation | Sync plastic LTM across hosts | Adapter fan-out, not continuous STDP |
| Homeostatic synaptic scaling | Box clip \(\Pi_{\mathcal{C}}\) | \(\|w-w_0\|_\infty\le\varepsilon\) after sync |
| Attention as scarce resource | Sync only \(d=40\) adapter | Never broadcast maturity corpus |
| LoRA/adapter checkpoint | Separate file from base prior | Plastic path ≠ maturity path |
| Eval freeze | `LOAD=0` / `PLASTICITY=0` | No sync/load/write under CI pins |

### 2.2 Artifact (unchanged from 3517)

\[
A_{\mathrm{plastic}}
=
\big(
  w^{\mathrm{plastic}},\;
  w_0^{\mathrm{hash}}=\texttt{ee35f1f}\ldots,\;
  \varepsilon,\;
  \mathrm{content\_hash}(A_{\mathrm{plastic}}),\;
  \mathrm{promote\_ready},\;
  \mathrm{schema}
\big)
\]

### 2.3 Sync operator (3518)

\[
A'_{\mathrm{plastic}}
=
\mathrm{Sync}_{E4}\big(A^{(h_1)}_{\mathrm{plastic}}, A^{(h_2)}_{\mathrm{plastic}}\big)
\quad\text{same tenant only}
\]

**Chosen approach (justified):**

1. **`shared_fs`** when `fs_identity ∈ {local, session}` and hosts share the plastic path → bit-identity via same file. **[Systems Architect]:** failure isolation is filesystem identity honesty from CLOUD-1607; **[Algorithmic Master]:** \(O(d)\) hash verify, no merge math needed when hashes match.
2. **`lww`** when peer path diverges: winner = higher `updates_applied`, tie-break on `content_hash` lexicographic max; re-verify clip; optional persist under `DURABLE_WRITE`. **[Algorithmic Master]:** \(O(d)\); closer to exact CRDT on floats is not worth the oscillation risk (see stress-test).
3. **`refused`:** cross-tenant; `prior_hash` mismatch; maturity path; `plane_split` without peer path (no silent remote bit-identity claim).

**Not claimed in this PoC:** full remote `plane_split` plastic RPC bit-identity (residual).

### 2.4 Honesty envelope field adds (not a new mode)

- `sync_ticket: "COGARCH-3518"`
- `sync_applied: bool`
- `sync_mode: "shared_fs" | "lww" | "refused" | "inactive"`
- `sync_reason`, `sync_content_hash`, `sync_peers` (redacted), `sync_fs_identity`
- keep 3515–3517 fields; `maturity_fs_mutated=false` always; `mcp_tools_new=0`

### 2.5 Phase 0 — human unlock (3517 enablement)

Product owner authorized controlled private-plane pins for **3517 durable plastic adapter** ops:

| Pin | Authorized value | Meaning |
|-----|------------------|---------|
| `SYMBOTREE_SIGMA_WEIGHTS_LOAD` | ≠0 | Cal path armed |
| `SYMBOTREE_PLASTICITY` | 1 | Session overlay / tint / durable / sync armed |
| `SYMBOTREE_PLASTIC_DURABLE_WRITE` | 1 | Persist plastic artifact |
| `SYMBOTREE_PLASTIC_PROMOTE_AUTHORIZE` | 1 | `promote_ready=true` on **plastic** only |

**Still forbidden:** overwrite `.symbotree/sigma-weights-maturity-v1.json`; treat promote as maturity retrain; auto-set `promote_ready` without the pin; CI default enablement.

Ticket refs: #203 / #204 / COGARCH-3517 / COGARCH-3518. Evidence section: `human_unlock_3517`.

---

## 3. Math claim / complexity

| Step | Bound |
|------|-------|
| Gate checks | \(O(1)\) |
| Load + hash verify \(d=40\) | \(O(d)=O(1)\) |
| LWW compare + install | \(O(d)\) |
| Full-corpus rescan | **refused** |
| Exact float CRDT / remote RPC bit-identity | **refused this ticket** |

**[Applied Mathematician]:** Clip invariant preserved by refusing artifacts with \(\|w-w_0\|_\infty>\varepsilon\) and re-checking before install. Shared_fs drift target: content_hash mismatch = 0 after sync. No closed-form clinic Precision@K claim without held labels.

---

## 4. Metrics / gate

| Metric | Target | How measured |
|--------|--------|--------------|
| Silent maturity drift | **0** | content_hash + sha256 across N≥3 lands / sync paths |
| Sync under default CI pins | **0** | `sync_applied=false`, `durable_written=false` |
| Cross-tenant sync | **0** | adversarial suite |
| Cal bypass sync/load | **0** | adversarial suite |
| Edge mutator | **0** | allowlist byte-stable (len=8) |
| Weight explosion | \(\|w-w_0\|_\infty\le\varepsilon\) | unit + sync reload |
| Auto promote without authorize | **0** | unit + evidence |
| Same-tenant shared_fs drift | **0** content_hash mismatch | two-session harness |
| `mcp_tools_new` | **0** | schema inventory |
| Non-regress 3508–3517 | envelopes present | live land/roam/evolve |

Env pins (CI defaults unchanged):

| Env | Default | Effect |
|-----|---------|--------|
| `SYMBOTREE_SIGMA_WEIGHTS_LOAD` | `0` (CI) | fail-closed |
| `SYMBOTREE_PLASTICITY` | unset/`0` | fail-closed |
| `SYMBOTREE_PLASTIC_DURABLE_WRITE` | unset/`0` | no durable write |
| `SYMBOTREE_PLASTIC_PROMOTE_AUTHORIZE` | unset/`0` | `promote_ready=false` |
| `SYMBOTREE_PLASTIC_SYNC_PEER` | unset | no peer LWW path |
| `SYMBOTREE_PLASTIC_SYNC_PEER_WORLD` | unset | peer tenant defaults to local world |

---

## 5. Falsifiers

- Silent maturity overwrite under any sync/promote path.
- Cal bypass sync (`sync_applied=true` without calibrated maturity).
- Edge allowlist gains mutators / `pack_context`.
- Cross-tenant sync succeeds.
- Claiming remote bit-identity without E4/`fs_identity` proof.
- New MCP tool or new `pack_context` mode.
- CI default enablement of plasticity/durable/sync pins.
- `promote_ready=true` without authorize pin.
- \(\|w-w_0\|_\infty>\varepsilon\) after sync.

---

## 6. Stress-test

- **Breaks:** Split-brain LWW oscillation if two hosts alternately write with equal `updates_applied` and oscillating hashes — mitigate with hash-compare-before-rewrite and single-writer durable pin discipline.
- **Scales badly:** Stale adapter after maturity rotate — `prior_hash` mismatch refuse is correct; fleet must re-seed. Overfit adapter propagated fleet-wide via shared_fs — human promote gate + clip bound are the brakes.
- **Dumb wins:** Single-host 3517 durable only, session-only 3515–3516, or frozen `PLASTICITY=0` beat fancy multi-host sync on short deterministic eval fixtures — that remains the CI path.

---

## 7. Residual risks

1. Full remote `plane_split` plastic RPC bit-identity still unproven (CLOUD-1607 residual).
2. Element-wise CRDT on float weights not implemented (LWW whole-artifact only).
3. Parallel tests must not leak enablement pins (`PlasticTestGuard` + restore maturity sha).
4. Live private-plane redeploy required before deployed binary emits `sync_*` fields.

---

## 8. Roadmap (buildable)

| Phase | Build | Deps | Math claim | Metric | Gate |
|------:|-------|------|------------|--------|------|
| **0** | Human unlock 3517 enablement evidence | 3517 + owner authorize | pins arm adapter only; maturity bytes fixed | maturity sha unchanged; promote maturity refuse | evidence `human_unlock_3517` |
| **1** | Shared_fs sync honesty + envelope | Phase 0 + fs_identity | bit-identity via shared path; \(O(d)\) | content_hash match; CI sync=0 | unit + live default-pin |
| **2** | LWW peer sync + cross-tenant refuse | Phase 1 | LWW on updates/hash; clip invariant | peer wins; cross-tenant=0 | unit + harness |
| **N (residual)** | Remote plane_split plastic RPC | E4 stitch | remote bit-identity | cross-host drift=0 remote | else keep refuse |

**Final falsifiable end-state:** Under operable private-plane with calibrated maturity, same-tenant co-located sessions sync a plastic adapter with clip-bounded weights, `sync_ticket=COGARCH-3518`, maturity hash `ee35f1f…` / sha256 `4e7891be…` unchanged, and default CI pins leave `sync_applied=false`. Failure of either proves the goal was not achieved.

---

## 9. What this PR does *not* do

- Widen `autonomy-edge` / set `SYMBOTREE_ALLOW_TOOLS=all`.
- Add a new MCP tool or `pack_context` mode.
- Rewrite STREAM-302.
- L5 auto-merge to `main`.
- Offline maturity retrain / new calibrated pin.
- Silently overwrite `.symbotree/sigma-weights-maturity-v1.json`.
- Claim full remote plane_split plastic RPC bit-identity.
- Make `PLASTICITY=1` / durable-write / sync-peer the CI default.
- Auto-set `promote_ready=true` without authorize pin.
