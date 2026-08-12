# AGENT-3712 | Multi-host fluency soak (mission + WorldCommit)

**Status:** `live_proven_post_redeploy` (PR #285 on plane tip `d2ce882`; unlock absent on plane defaults; `live_multi_host_claimed=false`)  
**Evidence:** [`AGENT-3712-multi-host-fluency-evidence.json`](./AGENT-3712-multi-host-fluency-evidence.json)  
**Unlock grant:** [`AGENT-3712-unlock-grant-evidence.json`](./AGENT-3712-unlock-grant-evidence.json)  
**Reuses:** WORLD-3607 `multi_host_soak`, COGARCH-3520 `session_fs_rpc`, WorldCommit honesty, mission compiler (3702/3711)  
**MCP:** `mcp_tools_new=0` (no new tool / no new `pack_context` mode)

### Post-redeploy (2026-08-12)

Private-plane tip `d2ce882` (merge PR #285). `fluency_multi_host_soak.rs` roam-hit;
`run_fluency_two_host_soak` query ok; sticky `e4_fs_stitch=absent_single_host_poc`;
runtime unlock **absent** on plane defaults (ENV/artifact not on plane FS);
maturity sha256 `5e29a6ec…` unchanged; tools=17. Residual: plane unlock + two real peers
for `live_multi_host_claimed` — do not invent hosts.

---

## 0. Locked transports + unlock-present live plan

| Transport | Role |
|-----------|------|
| `shared_fs` | Same-tenant peer snapshots / process-FS host dirs (primary tip-local proof) |
| `session_fs_rpc` | COGARCH-3520 sticky stitch path (stated; e4 advances only with real peers) |
| `plane_split_rpc` | COGARCH-3519 peer-path RPC |
| `documented_successor` | Explicit non-e4 successor (no silent e4 upgrade) |

**Unlock (WORLD-3607 ADR D7):**  
`SYMBOTREE_HUMAN_UNLOCK_3523_MULTI_HOST_SOAK` truthy **or** `.symbotree/human_unlock_3523_multi_host_soak.json` with `unlock_id` + `status:granted` → `UnlockStatus::Present`; else unlock-absent honesty (`multi_host_claimed=false`).

**Live plan (plane FS honesty):**

1. Tip-local: write gitignored unlock artifact **or** set ENV under same tip SHA.  
   Do **not** leave a granted artifact in the workspace tree when running CI —
   WORLD-3607 unlock-absent defaults must stay green (`multi_host_claimed=false`).  
2. Plane: artifact/ENV must be present **on plane FS / tip-local CLI under that tip** — agent workspace `.symbotree/` is **not** assumed visible to private-plane.  
3. Two-host claim requires two distinct `host_id` peers, same tenant, stated transport — **never** invent a second host from single-host sticky PoC.  
4. Fixture ENV_LOCK proves matrix; fixture-only **cannot** set `live_multi_host_claimed`.

---

## 1. Formal claim

\[
\begin{aligned}
&\mathrm{unlock}=1 \land \mathrm{same\_tenant} \land \mathrm{peer}:\\
&\quad (\mathrm{WorldCommit\ bit\text{-}id} \land \mathrm{mission\_select\ bit\text{-}id})\\
&\quad \lor\ \mathrm{LWW}_{\mathrm{documented}}(\mathrm{stated\ transport});\\
&\mathrm{cross\_tenant\_leakage}=0;\quad \mathrm{maturity\_fs\_mutated}=0;\\
&\mathrm{mcp\_tools\_new}=0;\quad \mathrm{Job\ A\ non\text{-}steal\ retained}.
\end{aligned}
\]

WorldCommit bit-identity: \((H(S),\mathrm{git\_sha},\mathrm{plastic\_content\_hash})\).  
Mission select bit-identity: same `mission_goal` → equal `mission_playbook_id` (and `j_estimate` when present).

---

## 2. Ship shape (thin glue)

| Piece | Path |
|-------|------|
| Fluency soak library | `crates/symbotree-daemon/src/fluency_multi_host_soak.rs` |
| Thin bin | `symbotree-fluency-multi-host-soak` |
| Integration | `crates/symbotree-daemon/tests/agent_3712_multi_host_fluency.rs` |
| Python mirror | `python/.../fluency_multi_host_soak.py` |
| WORLD-3607 base | unchanged semantics; fluency wraps `run_two_host_soak` |

---

## 3. Twelve-expert council

| Expert | Disposition |
|--------|-------------|
| **Systems Architect** | Reuse 3607 soak + thin bin; no new MCP surface; mission fluency rides WorldCommit / plastic sync honesty envelopes. |
| **Distributed Systems** | Two-host under `shared_fs` \| `lww` \| `plane_split_rpc` \| `session_fs_rpc`; peer-absent refuse; no silent success. |
| **Security / Tenancy** | Same-tenant only; `cross_tenant_leakage=0`; refuse foreign tenant. |
| **Reliability** | Unlock-absent path remains green; unlock-present requires real peers (or honest fixture matrix under ENV_LOCK). |
| **Performance** | Unlock \(O(1)\); tenant \(O(1)\); hash \(O(\|h\|)\); plastic LWW \(O(d)\); mission select \(O(\|P\|)\), \|P\|≤32; full-repo pack **REFUSED**. |
| **Observability** | Honesty: `multi_host_claimed`, `live_multi_host_claimed`, `e4_fs_stitch`, `sync_bit_identical` / LWW mode, transport, unlock source, `mission_select_bit_identical`, `maturity_fs_mutated=0`, `measurement_kind`. |
| **QA / CI** | Full local CI green; fixture unlock under ENV_LOCK ≠ live claim. |
| **Product** | Unlock GRANTED; still do not claim live two-host without two hosts / plane visibility. |
| **Docs** | Evidence JSON + notes; tickets.yaml → implemented after proof; epic residual honesty (3713 next). |
| **Ops / Plane** | Plane FS isolation documented; tip-local vs live MCP inventory; redeploy lag for plane ENV/artifact. |
| **Learning / Fluency** | Mission select + WorldCommit agree across hosts; do not regress AGENT-3711 Job A non-steal / Q fail-closed defaults. |
| **PoA Gatekeeper** | `gate_pass` for 3712 only with `unlock_present ∧ two-host evidence`; fixture-only cannot set `live_multi_host_claimed`. |

---

## 4. Complexity

| Op | Bound |
|----|-------|
| Unlock resolve | \(O(1)\) |
| Tenant check | \(O(1)\) |
| WorldCommit hash compare | \(O(\|h\|)\) |
| Mission select agree | \(O(1)\) after compile; compile \(O(\|P\|)\) |
| Plastic LWW | \(O(d)\) |
| Full-repo pack | **refused** |

---

## 5. Non-goals (hard)

- Fake two-host / claim live multi_host from single-host sticky PoC  
- New MCP tool or `pack_context` mode  
- Maturity overwrite / `LOAD=1` or `PLASTICITY=1` in CI  
- Starting AGENT-3713 / 3714  
- Treating unlock as L5 / maturity-retrain / MCP `mission` unlock  

---

## 6. Handoff

**Next:** AGENT-3713 task algebra suite \(\mathcal{F}\) + \(\mathrm{Cov}_{\mathcal{T}}\).  
**Residual:** plane unlock ENV/artifact + two real same-tenant peers for
`live_multi_host_claimed` — do not invent hosts. Next: AGENT-3713.
