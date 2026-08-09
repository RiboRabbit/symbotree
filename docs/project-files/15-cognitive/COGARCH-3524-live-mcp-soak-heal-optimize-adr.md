# COGARCH-3524 | Live MCP soak / bugfix / heal / enhance / optimize

**Type:** Architecture Decision Record (ADR)  
**Status:** Accepted — implemented (bounded ship cluster)  
**Location:** `15-cognitive/`  
**Depends on:** COGARCH-3508–3522 honesty envelopes live on private-plane; CLOUD-1609 session PathResolver  
**Invariants preserved:** C1–C8; one `pack_context` tool; `pack_context` off `autonomy-edge`; eviction ≻ clamp; no L5 auto-merge; no STREAM-302 rewrite; fail-closed plasticity defaults; **maturity \(H'=57319b31…\) / sha256 `5e29a6ec…` unchanged**; **`mcp_tools_new=0`**; edge allowlist byte-stable  
**Out of scope:** new MCP tools/modes; public-edge widen; `SYMBOTREE_ALLOW_TOOLS=all` on public; maturity retrain; COGARCH-3523 multi-host soak as sole focus; enabling plasticity/sync pins as CI defaults

---

## 0. Assumptions

1. **[Master Roadmapper]:** This ticket is a **working-list soak**, not “implement 3523 only.” Ship highest severity × blast radius × proof-cost cluster from live evidence.
2. **[Systems Architect]:** Session FS RPC chunk budget (`DEFAULT_FS_BYTE_BUDGET=32_000`) must not be the AST full-file read path.
3. **[Senior Developer]:** Live private-plane already stamps `bytes_source=plane_checkout` under session fallback — truncation was silent despite honest source stamp.
4. **[Algorithmic Master]:** Full-file AST read is \(O(B)\); chunked RPC stays \(O(\min(B,\mathrm{budget}))\). No asymptotic regression on land/roam.
5. **[QA Architect / Engineer]:** Phase 0 live matrix is the gate before code; unit tests lock LIVE-0001..0003; maturity restore pin stays `5e29a6ec…`.
6. **[Cognitive Neuroscientist / AI/ML]:** Attention as scarce resource ⇒ prefer smaller live payloads, but **never** silently drop the tail of a source file used for structural hashing (that is catastrophic forgetting of structure, not pruning).
7. **Product unlock:** `human_unlock_3523_multi_host_soak` noted as charter **LIVE-0006**; not shipped here.

---

## 1. Problem

Live Phase 0 soak (evidence JSON) found:

| ID | Class | Finding |
|----|-------|---------|
| LIVE-0001 | **bug** | Under `fs_identity=session`, `PathResolver::read_text` applied the 32KB RPC budget to plane-checkout fallback. `platform.rs` (199162 B) hashed as `sha256(first 32000)=58a7e00c…`, rooted as `ERROR`, and names past the truncate point failed “present in source but not in AST.” |
| LIVE-0002 | enhance | `world_id=""` landed successfully with empty sticky key. |
| LIVE-0003 | enhance | `list_promote_status` hard-failed `-32000` when promote-status.json absent. |

Residual backlog (not shipped): LIVE-0004 structured-refuse channel, LIVE-0005 empty-name `ok` policy, LIVE-0006 3523 charter, LIVE-0007/0008 env blockers, LIVE-0009 closed-loop CI discovery, LIVE-0010 rust surgery codegen.

---

## 2. Mechanism (named — no metaphor)

### 2.1 LIVE-0001 — separate chunked I/O from full-file parse ingress

| Borrow | Mechanism | Engineering property |
|--------|-----------|----------------------|
| Attention as scarce resource | RPC `workspace.fs.read` stays budgeted | Agent bridge payloads stay \(O(\mathrm{budget})\) |
| Catastrophic forgetting guard | AST ingress uses `read_full` | No silent mid-file drop of Tree-sitter input |
| Working-memory vs LTM | Chunk protocol ≠ corpus parse | Budget is transport, not semantic completeness |

**Claim.** Let \(B\) be file bytes and \(C=32000\). Before: AST saw \(X=\min(B,C)\). When \(B>C\), \(\Pr[\mathrm{root}=\mathrm{ERROR}]\) rises and name index completeness for identifiers with byte offset \(>C\) is 0. After: AST sees \(B\) for plane/OS; RPC still returns \(\min(B-C_{\mathrm{off}},C)\) with honesty fields `truncated` / `file_size` / `budget_bytes`.

**Proof sketch.** Live repro: `source_hash` matched \(\mathrm{SHA256}(file[0..C])\) not \(\mathrm{SHA256}(file)\). Unit: `plane_checkout_read_text_does_not_truncate_past_fs_byte_budget` asserts `read_text` length \(=B\) while `read` length \(=C\).

**Complexity.** `read_full`: \(O(B)\) time/space. Prior truncated path was \(O(C)\) but incorrect. No change to land Approx-PPR \(O(n\log n)\) bound.

### 2.2 LIVE-0002 — blank world_id refuse

\[
\mathrm{world\_id} \neq \varepsilon \quad\text{when the field is present.}
\]

Whitespace-only ⇒ `PlatformError` with explicit message. Omission still falls back to `session_id` then `"default"`.

### 2.3 LIVE-0003 — absent promote status honesty

`list_promote_status` returns JSON:

- `ok=true`, `status_present=false`, `main_untouched=true`
- `status.mode="absent"`, `force_push_main=false`, ticket `AUTONOMY-1506`

Corrupt JSON still errors (not silently invented success).

---

## 3. What shipped

| Change | Files |
|--------|-------|
| `PathResolver::read_full` + `read_text` uses it | `workspace_fs.rs` |
| RPC `workspace.fs.read` honesty: `truncated`, `file_size`, `budget_bytes` | `workspace_fs.rs` |
| Blank `world_id` refuse | `world.rs` |
| Absent promote-status structured reply | `platform.rs` |
| Edge byte-stable unit | `allowlist.rs` (`cogarch_3524_…`) |
| Phase 0 evidence + this ADR | `docs/project-files/15-cognitive/` |

**Not shipped:** new tools/modes, edge widen, maturity mutation, 3523 multi-host soak.

---

## 4. Phased roadmap (buildable)

### Phase 0 — Live baseline (done)

- Matrix + opportunity list committed.
- **Gate:** evidence JSON on branch before code.

### Phase 1 — LIVE-0001 full-file AST read (done)

- **Deps:** PathResolver session fallback.
- **Claim:** AST bytes \(=B\) for plane/OS.
- **Metric:** unit + live `source_hash` of `platform.rs` equals full-file sha256 after redeploy.
- **Gate:** `cargo test` green for new unit.

### Phase 2 — LIVE-0002 / LIVE-0003 honesty (done)

- **Deps:** Phase 1 not required but same PR.
- **Metric:** blank world_id refuse rate 100%; absent promote `status_present=false`.
- **Gate:** unit tests.

### Phase 3 — Redeploy live re-proof (ops)

- Re-run `query_ast_node` on `platform.rs`; expect non-ERROR root and resolvable `list_promote_status` name.
- Re-run `list_promote_status` absent path → structured.
- Confirm maturity sha256 still `5e29a6ec…`.

### Phase 4 — Residual backlog (explicit)

- LIVE-0004..0010 as listed in evidence; 3523 charter separate.

### Final falsifiable end-state

**Proven if:** after redeploy, session-plane `query_ast_node` on a \(B>32\mathrm{KB}\) Rust source reports `source_hash=\mathrm{SHA256}(full)\), root is not `ERROR` solely due to truncation, blank `world_id` refuses, absent promote status is structured with `main_untouched=true`, edge tools list length 8 unchanged, maturity pin unchanged.

**Falsified if:** `source_hash` still matches first 32KB, or maturity/edge widen, or new MCP tool appears (`mcp_tools_new≠0`).

---

## 5. Stress-test (council self-critique)

- **Where soak still misses:** concurrent land/roam lease races; true cross-tenant merge with two landed peers; USDT attach without allowlisted fixture; bpftime without built binary.
- **Where simpler unit would have been cheaper:** a single PathResolver test with a >32KB fixture would have caught LIVE-0001 without live MCP — live soak still needed to discover it was biting production agents on `platform.rs`.
- **Where elegance fails:** raising the RPC budget globally would inflate every `workspace.fs.read` transfer; splitting full vs chunked is the correct isolation.
- **Simpler alternative that can outperform:** for one-shot local OS-only daemons, disable session mode — but Cloud Agents need session; the full-read fix is required there.

---

## 6. QA matrix

| Layer | Coverage |
|-------|----------|
| Unit | `plane_checkout_read_text_does_not_truncate…`; `blank_world_id_is_refused`; `list_promote_status_absent_file…`; `cogarch_3524_keeps_pack_context_off_autonomy_edge` |
| Integration | existing LOAD=0 workspace tests; maturity restore autouse fixtures |
| Live MCP | Phase 0 matrix; post-redeploy Phase 3 re-proof |
| Regression | 3508–3522 envelope fields on land; `mcp_tools_new=0`; maturity sha256 `5e29a6ec…` |
| Flakiness pins | LOAD / PLASTICITY / … remain default-off; no new pin |

---

## 7. Decision

**Accept COGARCH-3524** as a live-soak ticket that ships LIVE-0001..0003 honesty/correctness fixes, leaves residual opportunities explicit, and does not expand into 3523 / L5 / edge / maturity retrain.
