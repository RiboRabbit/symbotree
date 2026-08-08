# COGARCH-3508 | Deploy Honesty Gate — Calibrated σ Live on Plane

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted — implementing  
**Location:** `15-cognitive/`  
**Depends on:** COGARCH-3505 default-on load; WORLD-3406 maturity prior (`content_hash=ee35f1f0…`); TINF-3203 sticky refresh  
**Invariants preserved:** C1–C8; one `pack_context` tool; `pack_context` off `autonomy-edge`; eviction ≻ clamp; no L5 auto-merge; no STREAM-302 rewrite; ADR D7 eval pin via `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0`  
**Blocks:** E2 quotient PoC (COGARCH-3509) and all later epoch work until this gate passes

---

## 0. Assumptions

1. **[Senior Developer]:** Merged `main` ≠ live process seeing agent `.symbotree/`. Plane packs with `bytes_source=plane_checkout`; ontology resolves weights via OS search roots, not session-staged agent bytes.
2. **[Systems Architect]:** Default-on (`unset ⇒ ON`) is necessary but not sufficient. A valid maturity/v1 artifact must be reachable from `workspace_root()` / search roots, or embedded as last resort.
3. **[AI/ML Specialist]:** This ships a **frozen offline prior** (WORLD-3406). Not online SGD. CI Cal/D7 stays pinned with `LOAD=0`.
4. **[Master Roadmapper]:** Phase 0 only. Do not open E2/E3/E5-depth/E6/E∞ here.
5. **[Out-of-the-Box]:** Constraint \(B\) and one-tool tax stay binding — deepen honesty/modes, do not add MCP tools.

---

## 1. Problem (measured 2026-08-08)

Live MCP `land`/`quest` hubs report:

| Field | Observed |
|-------|----------|
| `weight_source` | `fixed` |
| `fs_identity` | `session` |
| `bytes_source` | `plane_checkout` |
| `homeostasis.fatigue` | `threshold_up` |
| Agent `.symbotree/sigma-weights-maturity-v1.json` | present after local regen |
| Plane search root | missing maturity artifact (gitignored runtime path) |

**Claim (contrapositive):** Observed `fixed` with `sigma_weights_load_enabled()==true` ⇒ load off, missing artifact on plane root, parse fail, **or** stale binary without embedded prior.

---

## 2. Mechanism

Resolution order when load enabled:

1. `SYMBOTREE_SIGMA_WEIGHTS` override  
2. FS candidates under search roots (`SYMBOTREE_AGENT_WORKSPACE`, `SYMBOTREE_WORKSPACE`, Cargo/git walk-up from cwd):  
   - `.symbotree/sigma-weights-v1.json`  
   - `.symbotree/sigma-weights-maturity-v1.json`  
   - `docs/project-files/14-world/fixtures/sigma-weights-maturity-v1.json`  
3. **Embedded** WORLD-3406 maturity JSON (`include_str!`) — deploy honesty last resort  
4. Else `fixed`

Explicit `LOAD ∈ {0,false,no,off}` skips 2–3 → `fixed` (ADR D7).

**Complexity:** \(O(R\cdot P)\) path probes with \(R\le 4\) roots, \(P=3\) rel paths, plus \(O(d\cdot|C|)\) parse (\(d=10\), \(|C|=4\)).

**Given up:** CI must remember `LOAD=0` (now pinned in CircleCI + GH workflow). **Gained:** plane refresh / rebuilt binary surfaces `calibrated:<hash>` without tribal agent `.symbotree` sync.

---

## 3. Operator runbook (one line + steps)

**One-liner:** After merge, `bash scripts/refresh_private_plane_host.sh --ref origin/main --restart-daemon` (syncs maturity artifact, rebuilds, restarts).

1. Confirm artifact on plane:  
   `test -f "$SYMBOTREE_WORKSPACE/.symbotree/sigma-weights-maturity-v1.json" \|\| test -f "$SYMBOTREE_WORKSPACE/docs/project-files/14-world/fixtures/sigma-weights-maturity-v1.json"`
2. Refresh + restart daemon (embedded prior covers FS miss after rebuild).
3. Smoke MCP `pack_context` `land`/`quest` with LOAD unset → hubs `weight_source` starts with `calibrated:`.
4. Pin `SYMBOTREE_SIGMA_WEIGHTS_LOAD=0` (or restart with that env) → `weight_source=fixed`.
5. Rollback: keep `LOAD=0` or remove override; no STREAM rewrite.

---

## 4. Metrics / gate

| Metric | Target | Failed if |
|--------|--------|-----------|
| Live hubs `weight_source` (LOAD unset) | ∈ {`calibrated:*`,`override:*`,…} on ≥95% loci | Still `fixed` after refresh+artifact/embed |
| Live hubs under `LOAD=0` | `fixed` | Non-fixed under explicit disable |
| `context_loss` / `clamped` | false on happy path | true |
| Edge allowlist | unchanged; no `pack_context` | widened |
| New MCP tools | 0 | >0 |

---

## 5. Falsifiers

- Artifact committed + load enabled + rebuilt daemon still stamps `fixed` with valid JSON.
- `LOAD=0` still stamps `calibrated:*`.
- Refresh script drops maturity sync and plane stays file-less without embedded binary.
- Edge allowlist gains `pack_context` or mutators.
- STREAM-302 dialect rewrite.

---

## 6. Residual risks

1. **Stale live process:** Until sticky refresh rebuilds/restarts, pre-3508 binaries stay `fixed` even with committed fixture.
2. **Plane sync lag:** Detached checkout without fixture path + old binary = `fixed`.
3. **CI pin drift:** Forgetting `LOAD=0` on a new CI job lets default-on + embedded prior bias Cal/D7 eval.
4. **Session vs OS:** Agent-only `.symbotree` still does not feed ontology until plane OS or embed sees it.

---

## 7. Stress-test

- **Breaks:** Treating agent workspace presence as deploy proof.
- **Scales badly:** Pairwise sync of hub bodies instead of placing one JSON prior.
- **Dumb wins:** Known path → `query_ast_node` + `edit`; CI `policy=fast` + `LOAD=0`.
