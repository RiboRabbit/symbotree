# COGARCH-3519 | Remote plane_split plastic RPC / E4 bit-identity (same-tenant; hash-audited)

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted — implemented (PoC; live two-host CLOUD-1609 stitch residual)  
**Location:** `15-cognitive/`  
**Depends on:** COGARCH-3518 shared_fs/LWW PoC; CLOUD-1607 `fs_identity`; CLOUD-1609 session FS-RPC allowlist (`.symbotree/**`); COGARCH-3517 durable plastic; COGARCH-3508 calibrated maturity `ee35f1f…`; 3509–3516 honesty non-regress  
**Invariants preserved:** C1–C8; one `pack_context` tool; `pack_context` off `autonomy-edge`; eviction ≻ clamp; no L5 auto-merge; clinic stays `sandbox_human_merge` / `main_untouched`; no STREAM-302 rewrite; ADR D7 eval pin via `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`; CI `policy=fast`; **fail-closed plasticity default**; **3507 cross-tenant refuse**; **3515–3518 honesty non-regress**; **zero silent maturity FS mutation**  
**Out of scope:** new MCP tools / new `pack_context` modes; public-edge mutators; L5 auto-merge; offline maturity retrain / new calibrated pin; element-wise float CRDT; CI default enablement of PLASTICITY / DURABLE_WRITE / PROMOTE_AUTHORIZE / SYNC_PEER / SYNC_RPC; inventing a new public mutator transport

---

## 0. Assumptions

1. **[Master Roadmapper]:** Ships **3519 only** — remote `plane_split` plastic RPC / E4 bit-identity on top of 3518. Maturity retrain remains a separate ticket.
2. **[Systems Architect]:** Consume CLOUD-1607/1609 primitives (`fs_identity`, peer-path stand-in for session FS-RPC get of `.symbotree/sigma-weights-plastic-v1.json`). No new public MCP mutator.
3. **[Senior Developer]:** Maturity loader in `ontology.rs` remains sole maturity authority; sync never writes maturity filename.
4. **[Algorithmic Master]:** RPC/sync \(O(d)\) with \(d=40\); hash compare before rewrite; no full-corpus rescan.
5. **[AI/ML]:** Plastic adapter remains a **separate checkpoint** from calibrated maturity (3508). Eval stays frozen under `LOAD=0` / `PLASTICITY=0`.
6. **[Cognitive Neuroscientist]:** Remote sync ≈ **systems consolidation across physically separated loci** (inter-host LTM of the plastic adapter), not continuous STDP and not WM overwrite of the calibrated prior. Homeostatic box \(\Pi_{\mathcal{C}}\) remains invariant after remote sync/merge/reload. Attention as scarce resource ⇒ sync only \(d=40\).
7. **[Out-of-the-Box]:** Constraint is the feature — `plane_split` without peer+RPC pin refuses with a named reason; never silent pretend-local.
8. **Product ask:** 3518 ADR residual froze remote plane_split plastic RPC as next; human unlock for 3517 durable pins still in force (`human_unlock_3517` + `human_unlock_continuity_3519`; ticket refs #203/#204/#205/#206).

---

## 1. Problem

3518 makes `shared_fs` / `lww` work under `fs_identity ∈ {local, session}` and **refuses** `plane_split` without peer proof (`e4_remote_bit_identity_unproven`). Same-tenant hosts under `fs_identity=plane_split` need a **first-class success path** (or honest refuse with a named missing primitive) that proves remote bit-identity via hash audit — without inventing a new public mutator transport.

---

## 2. Mechanism (named — no metaphor)

### 2.1 Biological / ML borrows → engineering properties

| Borrow | Mechanism | Engineering property |
|--------|-----------|----------------------|
| Systems consolidation across loci | Inter-host plastic LTM sync | Adapter fan-out across split FS identities |
| Homeostatic synaptic scaling | Box clip \(\Pi_{\mathcal{C}}\) | \(\|w-w_0\|_\infty\le\varepsilon\) after remote sync |
| Attention as scarce resource | Sync only \(d=40\) adapter | Never broadcast maturity corpus |
| LoRA/adapter checkpoint | Separate file from base prior | Plastic path ≠ maturity path |
| Catastrophic forgetting guard | `prior_hash` must match maturity | Stale adapter after rotate → fail closed |
| Eval freeze | `LOAD=0` / `PLASTICITY=0` | No sync/load/write under CI pins |

### 2.2 Chosen approach (justified)

**[Systems Architect] + [Algorithmic Master]:** Prefer **hash-audited peer-path pull** as the harness stand-in for CLOUD-1609 `workspace.fs.read` of the plastic artifact under `fs_identity=plane_split`:

1. **`plane_split_rpc`** when `fs_identity=plane_split` ∧ `SYMBOTREE_PLASTIC_SYNC_RPC=1` ∧ `SYMBOTREE_PLASTIC_SYNC_PEER` points at a hash-audited peer plastic blob (never maturity filename) ∧ same tenant ∧ Cal ∧ LOAD≠0 ∧ PLASTICITY.
   - content_hash match ⇒ `sync_bit_identical=true`, reason `plane_split_rpc_bit_identical`
   - diverge ⇒ whole-artifact LWW (updates_applied, then content_hash); `sync_bit_identical=false`; reason `plane_split_rpc_lww_*`; optional persist under `DURABLE_WRITE`
2. **`refused`:** plane_split without peer (`e4_remote_bit_identity_unproven`); plane_split with peer but RPC pin off (`plane_split_rpc_pin_disabled`); cross-tenant; `prior_hash` mismatch; maturity path; clip broken.
3. **3518 non-regress:** `local`/`session` shared_fs and peer LWW unchanged (`sync_transport=shared_path` | `peer_path`).

**Why not invent a new MCP tool:** CLOUD-1609 already allowlists `.symbotree/**` writes via session FS-RPC; peer-path env is the local/unit proof that the pulled blob is bit-identical after hash audit. **[QA Architect]:** Claiming remote bit-identity without `content_hash` proof is a falsifier.

**Complexity:** Load + hash + LWW install \(O(d)=O(1)\) for \(d=40\). Full-corpus rescan refused. Exact float CRDT not claimed (residual).

### 2.3 Honesty envelope field adds (not a new mode)

- keep `sync_ticket: "COGARCH-3518"` (parent) + add `remote_ticket: "COGARCH-3519"`
- `sync_mode` may include `"plane_split_rpc" | "shared_fs" | "lww" | "refused" | "inactive"`
- `sync_transport`: `"none" | "shared_path" | "peer_path" | "peer_path_rpc"`
- `sync_rpc_ok: bool`, `sync_bit_identical: bool`, `sync_content_hash` (unchanged semantics)
- `sync_fs_identity` correlates with CLOUD-1607 stamp; do not duplicate poorly
- correlate sticky `e4_fs_stitch` honestly (live plane may still show `absent_single_host_poc` until ops stitch); never pretend stitch succeeded
- keep 3515–3518 fields; `maturity_fs_mutated=false` always; `mcp_tools_new=0`

### 2.4 Phase 0 — unlock continuity

Product owner unlock for **3517 durable plastic** remains in force; 3519 adds sync/RPC/FS pins for controlled enablement only:

| Pin | Authorized value | Meaning |
|-----|------------------|---------|
| `SYMBOTREE_SIGMA_WEIGHTS_LOAD` | ≠0 | Cal path armed |
| `SYMBOTREE_PLASTICITY` | 1 | Overlay / tint / durable / sync armed |
| `SYMBOTREE_PLASTIC_DURABLE_WRITE` | 1 | Persist plastic artifact |
| `SYMBOTREE_PLASTIC_PROMOTE_AUTHORIZE` | 1 | `promote_ready=true` on **plastic** only |
| `SYMBOTREE_FS_IDENTITY` | `plane_split` | Honest split identity |
| `SYMBOTREE_PLASTIC_SYNC_PEER` | peer plastic path | Hash-audited pull stand-in for FS-RPC get |
| `SYMBOTREE_PLASTIC_SYNC_PEER_WORLD` | same-tenant world_id | Tenant partition check |
| `SYMBOTREE_PLASTIC_SYNC_RPC` | 1 | Arms plane_split_rpc success path |

**Still forbidden:** overwrite maturity; treat promote as maturity retrain; CI default enablement.

Evidence: `human_unlock_3517` + `human_unlock_continuity_3519` (refs #203/#204/#205/#206).

---

## 3. Math claim / complexity

| Step | Bound |
|------|-------|
| Gate checks (LOAD/PLASTICITY/Cal/tenant/RPC pin) | \(O(1)\) |
| Peer load + content_hash verify \(d=40\) | \(O(d)=O(1)\) |
| LWW compare + install + optional persist | \(O(d)\) |
| Full-corpus / maturity rescan | **refused** |
| Element-wise float CRDT | **refused this ticket** |

**[Applied Mathematician]:** Bit-identical claim is falsifiable: \(\mathrm{content\_hash}(A_{\mathrm{local}})=\mathrm{content\_hash}(A_{\mathrm{peer}})\) after RPC pull. Clip invariant: refuse if \(\|w-w_0\|_\infty>\varepsilon\). No closed-form clinic Precision@K claim without held labels.

---

## 4. Metrics / gate

| Metric | Target | How measured |
|--------|--------|--------------|
| Silent maturity drift | **0** | content_hash + sha256 across N≥3 lands / sync paths |
| Sync under default CI pins | **0** | `sync_applied=false`, `durable_written=false` |
| Cross-tenant sync | **0** | adversarial suite |
| Cal bypass sync/load | **0** | adversarial suite |
| Edge mutator | **0** | allowlist byte-stable (len=8) |
| Weight explosion | \(\|w-w_0\|_\infty\le\varepsilon\) | unit + remote sync reload |
| Fake remote bit-identity | **0** | plane_split claims require hash proof + RPC pin |
| Same-tenant remote sync drift (bit-identical mode) | **0** content_hash mismatch | two-host / peer-path harness |
| Non-regress 3508–3518 | envelopes present | live land/roam/evolve |
| `mcp_tools_new` | **0** | schema inventory |

---

## 5. Falsifiers

- Silent maturity overwrite under any sync/promote path.
- Cal bypass sync.
- Edge allowlist gains mutators / `pack_context`.
- Cross-tenant sync succeeds.
- Claiming `sync_bit_identical=true` / `plane_split_rpc` without hash proof + RPC pin.
- New MCP tool or new `pack_context` mode.
- CI default enablement of plasticity/durable/sync/RPC pins.
- Auto-merge to `main`.
- \(\|w-w_0\|_\infty>\varepsilon\) after remote sync.

---

## 6. Stress-test

- **Breaks:** Split-brain oscillation if two plane_split hosts alternately LWW-write with equal `updates_applied` — mitigate with hash-compare-before-rewrite and single-writer durable pin discipline.
- **Scales badly:** Stale adapter after maturity rotate — `prior_hash` mismatch refuse is correct; fleet must re-seed. RPC partition pretending success — without peer load / hash verify we refuse; never invent bit-identity.
- **Overfit fleet-wide:** Propagating a bad adapter via RPC — human promote gate + clip bound are the brakes; CI stays `PLASTICITY=0`.
- **Dumb wins:** 3518 shared_fs only, single-host 3517 durable, or frozen `PLASTICITY=0` beat fancy remote RPC on short deterministic eval fixtures — that remains the CI path.

---

## 7. Residual risks / next tickets

1. Full live two-host CLOUD-1609 session FS-RPC get/put against a remote plane checkout (ops stitch); sticky `e4_fs_stitch` may remain `absent_single_host_poc` until then.
2. Element-wise CRDT on float weights (beyond whole-artifact LWW).
3. Offline maturity retrain / new calibrated pin (explicitly out of scope).
4. L5 auto-merge still refused.

---

## 8. Roadmap (buildable)

| Phase | Build | Deps | Math claim | Metric | Gate |
|------:|-------|------|------------|--------|------|
| **0** | Unlock continuity + default-pin / controlled enablement evidence | 3517 unlock + 3518 | pins arm adapter only; maturity bytes fixed | maturity sha unchanged; live `sync_applied=false` | evidence `human_unlock_*` |
| **1** | plane_split refuse honesty + envelope field adds | Phase 0 | no fake remote identity | refuse without peer/RPC pin | unit |
| **2** | plane_split_rpc bit-identical + LWW peer-path PoC | Phase 1 + SYNC_RPC + SYNC_PEER | hash equality ⇒ bit-identical; else LWW \(O(d)\) | drift=0 in bit-identical mode; clip holds | unit + harness |
| **3** | Catalog/ADR/evidence/CI hygiene + live MCP proof | Phase 2 | envelopes present; mcp_tools_new=0 | live default-pin fail-closed | catalog `implemented` |
| **N** | Residuals (live two-host FS-RPC stitch; float CRDT; maturity retrain) | Phase 3 | — | — | separate tickets |

**Final falsifiable end-state:** Under operable private-plane with calibrated maturity, same-tenant `plane_split` hosts with SYNC_RPC+SYNC_PEER sync a plastic adapter with proven bit-identity or honest LWW, `remote_ticket=COGARCH-3519`, maturity hash `ee35f1f…` / sha256 `4e7891be…` unchanged, and default CI pins leave `sync_applied=false`. Failure of either proves the goal was not achieved.

---

## 9. What this PR does *not* do

- Widen `autonomy-edge` / set `SYMBOTREE_ALLOW_TOOLS=all`.
- Add a new MCP tool or `pack_context` mode.
- Rewrite STREAM-302.
- L5 auto-merge to `main`.
- Offline maturity retrain / new calibrated pin.
- Silently overwrite `.symbotree/sigma-weights-maturity-v1.json`.
- Make `PLASTICITY=1` / durable-write / sync-peer / sync-rpc the CI default.
- Invent cross-tenant plastic merge/sync.
- Claim live two-host CLOUD-1609 stitch when sticky still reports `absent_single_host_poc`.
