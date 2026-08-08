# COGARCH-3520 | Live CLOUD-1609 session FS-RPC plastic stitch / E4 `e4_fs_stitch` honesty

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted — implemented (PoC; ops second-host redeploy residual)  
**Location:** `15-cognitive/`  
**Depends on:** COGARCH-3519 peer-path plane_split_rpc PoC; CLOUD-1609 session FS-RPC / PathResolver; CLOUD-1607 `fs_identity`; COGARCH-3517–3518; COGARCH-3508 calibrated maturity `ee35f1f…`; 3509–3516 honesty non-regress  
**Invariants preserved:** C1–C8; one `pack_context` tool; `pack_context` off `autonomy-edge`; eviction ≻ clamp; no L5 auto-merge; clinic stays `sandbox_human_merge` / `main_untouched`; no STREAM-302 rewrite; ADR D7 eval pin via `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`; CI `policy=fast`; **fail-closed plasticity default**; **3507 cross-tenant refuse**; **3515–3519 honesty non-regress**; **zero silent maturity FS mutation**  
**Out of scope:** new MCP tools / new `pack_context` modes; public-edge mutators; L5 auto-merge; offline maturity retrain / new calibrated pin; element-wise float CRDT; CI default enablement of PLASTICITY / DURABLE_WRITE / PROMOTE_AUTHORIZE / SYNC_PEER / SYNC_RPC / WORKSPACE_SESSION

---

## 0. Assumptions

1. **[Master Roadmapper]:** Ships **3520 only** — live session FS-RPC plastic stitch + sticky `e4_fs_stitch` honesty on top of 3519. Maturity retrain remains a separate ticket.
2. **[Systems Architect]:** Consume CLOUD-1609 `PathResolver` (`workspace.fs.{stat,read,write,list}` allowlist `.symbotree/**`) under `SYMBOTREE_WORKSPACE_SESSION`. No new public MCP mutator.
3. **[Senior Developer]:** Maturity loader in `ontology.rs` remains sole maturity authority; sync never writes maturity filename.
4. **[Algorithmic Master]:** Session FS-RPC sync \(O(d)+O(B)\) with \(d=40\), \(B\le 32000\); hash compare before rewrite; no full-corpus rescan.
5. **[AI/ML]:** Plastic adapter remains a **separate checkpoint** from calibrated maturity (3508). Eval stays frozen under `LOAD=0` / `PLASTICITY=0`.
6. **[Cognitive Neuroscientist]:** Live FS-RPC stitch ≈ **systems consolidation across physically separated loci over a real transport** (inter-host LTM of the plastic adapter), not continuous STDP and not WM overwrite of the calibrated prior. Homeostatic box \(\Pi_{\mathcal{C}}\) remains invariant. Attention as scarce resource ⇒ sync only \(d=40\); respect CLOUD-1609 byte budget.
7. **[Out-of-the-Box]:** Constraint is the feature — missing session bridge refuses with a named reason; peer-path_rpc success must **not** upgrade `e4_fs_stitch` (that would lie about live stitch).
8. **Product ask:** 3519 ADR residual froze live two-host CLOUD-1609 session FS-RPC stitch as next; human unlock for 3517 durable pins still in force (`human_unlock_3517` + `human_unlock_continuity_3520`; ticket refs #203–#208).

---

## 1. Problem

3519 proves remote bit-identity via a **peer-path stand-in** for CLOUD-1609 get (`sync_transport=peer_path_rpc`) while sticky still advertises `e4_fs_stitch=absent_single_host_poc`. Same-tenant hosts need a **first-class session FS-RPC success path** that (a) consumes live PathResolver get/put and (b) upgrades sticky stitch honesty only after a hash-audited RPC round-trip — never while claiming `absent_single_host_poc`.

---

## 2. Mechanism (named — no metaphor)

### 2.1 Biological / ML borrows → engineering properties

| Borrow | Mechanism | Engineering property |
|--------|-----------|----------------------|
| Systems consolidation across loci over a real transport | Inter-host plastic LTM via session FS-RPC | Adapter fan-out across split / session identities |
| Homeostatic synaptic scaling | Box clip \(\Pi_{\mathcal{C}}\) | \(\|w-w_0\|_\infty\le\varepsilon\) after RPC sync |
| Attention as scarce resource | Sync only \(d=40\) adapter; \(B\le 32000\) | Never broadcast maturity corpus |
| LoRA/adapter checkpoint | Separate file from base prior | Plastic path ≠ maturity path |
| Catastrophic forgetting guard | `prior_hash` must match maturity | Stale adapter after rotate → fail closed |
| Eval freeze | `LOAD=0` / `PLASTICITY=0` | No sync/load/write under CI pins |

### 2.2 Chosen approach (justified)

**[Systems Architect] + [Algorithmic Master]:** Prefer **hash-audited CLOUD-1609 session PathResolver** over inventing a new mutator:

1. **`session_fs_rpc`** when `SYMBOTREE_PLASTIC_SYNC_RPC=1` ∧ `SYMBOTREE_WORKSPACE_SESSION` set ∧ same tenant ∧ Cal ∧ LOAD≠0 ∧ PLASTICITY:
   - If `SYNC_PEER` set: stage peer plastic bytes into session (`PathResolver::stage_bytes` on `.symbotree/sigma-weights-plastic-v1.json`), then `read` back (get) → content_hash audit
   - Else: direct session `read` of the plastic key (live two-host: peer already wrote via `workspace.fs.write`)
   - content_hash match ⇒ `sync_bit_identical=true`; else whole-artifact LWW
   - `sync_transport=session_fs_rpc`, `sync_rpc_ok=true` on successful get
   - sticky `e4_fs_stitch` → `session_fs_rpc_proven` **only** on applied session_fs_rpc success
2. **3519 non-regress:** `plane_split` + SYNC_RPC + SYNC_PEER **without** session → `peer_path_rpc` (does **not** upgrade `e4_fs_stitch`)
3. **`refused`:** session bridge missing under plane_split+RPC (`session_fs_rpc_bridge_missing`); byte budget; maturity path; cross-tenant; `prior_hash` mismatch; clip broken
4. **Never** leave `e4_fs_stitch=absent_single_host_poc` while advertising a proven live stitch

**Complexity:** Gate \(O(1)\); session stage+get \(O(B)\) with \(B\le 32000\); hash + LWW \(O(d)=O(1)\) for \(d=40\). Full-corpus rescan refused. Exact float CRDT not claimed (residual).

### 2.3 Honesty envelope field adds (not a new mode)

- keep `sync_ticket: "COGARCH-3518"`, `remote_ticket: "COGARCH-3519"`
- add `stitch_ticket: "COGARCH-3520"`
- `sync_mode` may include `"session_fs_rpc" | "plane_split_rpc" | "shared_fs" | "lww" | "refused" | "inactive"`
- `sync_transport`: `"none" | "shared_path" | "peer_path" | "peer_path_rpc" | "session_fs_rpc"`
- `sync_rpc_ok` / `sync_bit_identical` / `sync_content_hash` remain authoritative for bit-identity claims
- sticky `e4_fs_stitch`: `absent_single_host_poc` | `session_fs_rpc_proven` | `refused_<reason>`
- keep 3515–3519 fields; `maturity_fs_mutated=false` always; `mcp_tools_new=0`

### 2.4 Phase 0 — unlock continuity

Product owner unlock for **3517 durable plastic** remains in force; 3520 adds session/sync/RPC/FS pins for controlled enablement only:

| Pin | Authorized value | Meaning |
|-----|------------------|---------|
| `SYMBOTREE_SIGMA_WEIGHTS_LOAD` | ≠0 | Cal path armed |
| `SYMBOTREE_PLASTICITY` | 1 | Overlay / tint / durable / sync armed |
| `SYMBOTREE_PLASTIC_DURABLE_WRITE` | 1 | Persist plastic artifact |
| `SYMBOTREE_PLASTIC_PROMOTE_AUTHORIZE` | 1 | `promote_ready=true` on **plastic** only |
| `SYMBOTREE_WORKSPACE_SESSION` | session id | CLOUD-1609 PathResolver bridge |
| `SYMBOTREE_FS_IDENTITY` | `plane_split` / detected session | Honest identity |
| `SYMBOTREE_PLASTIC_SYNC_PEER` | peer plastic path | Optional stage source |
| `SYMBOTREE_PLASTIC_SYNC_PEER_WORLD` | same-tenant world_id | Tenant partition check |
| `SYMBOTREE_PLASTIC_SYNC_RPC` | 1 | Arms session_fs_rpc / plane_split_rpc |

**Still forbidden:** overwrite maturity; treat promote as maturity retrain; CI default enablement.

Evidence: `human_unlock_3517` + `human_unlock_continuity_3520` (refs #203–#208).

---

## 3. Math claim / complexity

| Step | Bound |
|------|-------|
| Gate checks (LOAD/PLASTICITY/Cal/tenant/RPC/session) | \(O(1)\) |
| Session stage + get \(B\le 32000\) | \(O(B)\) |
| content_hash verify \(d=40\) | \(O(d)=O(1)\) |
| LWW compare + install + optional persist | \(O(d)\) |
| Full-corpus / maturity rescan | **refused** |
| Element-wise float CRDT | **refused this ticket** |

**[Applied Mathematician]:** Bit-identical claim is falsifiable: \(\mathrm{content\_hash}(A_{\mathrm{local}})=\mathrm{content\_hash}(A_{\mathrm{session\_get}})\) after RPC pull. Clip invariant: refuse if \(\|w-w_0\|_\infty>\varepsilon\). No closed-form clinic Precision@K claim without held labels.

---

## 4. Metrics / gate

| Metric | Target | How measured |
|--------|--------|--------------|
| Silent maturity drift | **0** | content_hash + sha256 across N≥3 lands / sync paths |
| Sync under default CI pins | **0** | `sync_applied=false`, `durable_written=false` |
| Cross-tenant sync | **0** | adversarial suite |
| Cal bypass sync/load | **0** | adversarial suite |
| Edge mutator | **0** | allowlist byte-stable (len=8) |
| Weight explosion | \(\|w-w_0\|_\infty\le\varepsilon\) | unit + session sync reload |
| Fake `e4_fs_stitch` / fake remote bit-identity | **0** | stitch claims require session FS-RPC hash proof |
| Same-tenant live RPC sync drift (bit-identical mode) | **0** content_hash mismatch | session FS-RPC harness |
| Non-regress 3508–3519 | envelopes present | live land/roam/evolve |
| `mcp_tools_new` | **0** | schema inventory |

---

## 5. Falsifiers

- Silent maturity overwrite under any sync/promote path.
- Cal bypass sync.
- Edge allowlist gains mutators / `pack_context`.
- Cross-tenant sync succeeds.
- Claiming `sync_bit_identical=true` / `session_fs_rpc_proven` without hash proof + session RPC.
- Leaving `e4_fs_stitch=absent_single_host_poc` while advertising proven stitch.
- Upgrading `e4_fs_stitch` on peer_path_rpc-only success.
- New MCP tool or new `pack_context` mode.
- CI default enablement of plasticity/durable/sync/RPC/session pins.
- Auto-merge to `main`.
- \(\|w-w_0\|_\infty>\varepsilon\) after remote sync.

---

## 6. Stress-test

- **Breaks:** RPC partition pretending success — without session get / hash verify we refuse; never invent bit-identity. Session mirror drift if stage succeeds but get returns stale bytes — hash mismatch forces LWW or refuse, not silent install of unproven identity.
- **Scales badly:** Sticky lease oscillation if hosts alternately LWW-write equal `updates_applied` — mitigate with hash-compare-before-rewrite and single-writer durable pin discipline. Overfit adapter propagated fleet-wide via session FS — human promote gate + clip bound are the brakes; CI stays `PLASTICITY=0`.
- **Dumb wins:** 3519 peer-path only, 3518 shared_fs, single-host 3517 durable, or frozen `PLASTICITY=0` beat fancy session FS-RPC on short deterministic eval fixtures — that remains the CI path.

---

## 7. Residual risks / next tickets

1. Ops redeploy of private-plane so live land advertises `stitch_ticket=COGARCH-3520` (code ships now; deployed plane lags until redeploy).
2. True second-host CLOUD-1609 bridge when unavailable from the agent — largest honest local harness is WORKSPACE_SESSION + SYNC_RPC + SYNC_PEER stage→get.
3. Element-wise CRDT on float weights (beyond whole-artifact LWW).
4. Offline maturity retrain / new calibrated pin (explicitly out of scope).
5. L5 auto-merge still refused.

---

## 8. Roadmap (buildable)

| Phase | Build | Deps | Math claim | Metric | Gate |
|------:|-------|------|------------|--------|------|
| **0** | Unlock continuity + default-pin / controlled enablement evidence | 3517 unlock + 3519 | pins arm adapter only; maturity bytes fixed | maturity sha unchanged; live `sync_applied=false` | evidence `human_unlock_*` |
| **1** | Session FS-RPC pull + envelope/`e4_fs_stitch` field adds | Phase 0 + CLOUD-1609 PathResolver | no fake stitch without hash | refuse bridge-missing / budget | unit |
| **2** | session_fs_rpc bit-identical + LWW PoC; sticky proven upgrade | Phase 1 + WORKSPACE_SESSION + SYNC_RPC | hash equality ⇒ bit-identical; else LWW \(O(d)\) | drift=0 in bit-identical mode; `e4_fs_stitch=session_fs_rpc_proven` | unit + harness |
| **3** | Catalog/ADR/evidence/CI hygiene + live MCP default-pin proof | Phase 2 | envelopes present; mcp_tools_new=0 | live default-pin fail-closed | catalog `implemented` |
| **N** | Residuals (ops redeploy; second-host bridge; float CRDT; maturity retrain) | Phase 3 | — | — | separate tickets |

**Final falsifiable end-state:** Under operable private-plane with calibrated maturity, same-tenant hosts with WORKSPACE_SESSION+SYNC_RPC sync a plastic adapter via session FS-RPC with proven bit-identity or honest LWW, `stitch_ticket=COGARCH-3520`, sticky `e4_fs_stitch=session_fs_rpc_proven` only after hash proof, maturity hash `ee35f1f…` / sha256 `4e7891be…` unchanged, and default CI pins leave `sync_applied=false`. Failure of either proves the goal was not achieved.

---

## 9. What this PR does *not* do

- Widen `autonomy-edge` / set `SYMBOTREE_ALLOW_TOOLS=all`.
- Add a new MCP tool or `pack_context` mode.
- Rewrite STREAM-302.
- L5 auto-merge to `main`.
- Offline maturity retrain / new calibrated pin.
- Silently overwrite `.symbotree/sigma-weights-maturity-v1.json`.
- Make `PLASTICITY=1` / durable-write / sync-peer / sync-rpc / WORKSPACE_SESSION the CI default.
- Invent cross-tenant plastic merge/sync.
- Claim live two-host stitch while sticky still reports `absent_single_host_poc` without an RPC hash proof.
- Element-wise float CRDT.
