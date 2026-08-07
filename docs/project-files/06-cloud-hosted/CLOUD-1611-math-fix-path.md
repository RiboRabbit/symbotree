# CLOUD-1611 | Mathematical fix architecture (R3–R14)

**Type:** Architecture / optimization path (derived from live soak measurements)  
**Inputs:** [adversarial soak](./CLOUD-1611-adversarial-soak-p3.md), `world.rs` constants, `platform.rs` clamp  
**Goal:** Minimize agent-visible honesty failures per unit of change, under hard denies

---

## 0. Measured constants (not guesses)

| Symbol | Value | Source |
|--------|------:|--------|
| `SCHEMA_HEADROOM` \(H\) | 2200 | `world.rs` |
| `MIN_LAND_BODY` \(M\) | **1400** | `world.rs` (raised from 1200; floor residual) |
| Advertised floor \(B_{\min}^{\mathrm{adv}} = H+M\) | **3600** | land/quest refuse |
| `LAND_BUDGET_FRACTION` \(\phi\) | 0.35 | `world.rs` |
| First-land@3600 `LAND_tokens` | 782 | soak R8 |
| First-land@3600 `original_tokens` | **3741** | soak R8 outer clamp |
| Implied serialized overhead \(O = 3741-782\) | **2959** | soak |
| Headroom deficit \(\Delta H = O - H\) | **759** | soak |
| First operable unclamped land | **3800** | soak |
| land@4000 hubs / `hub_stream_cov` | 2 / 0.643 | soak R4 |
| land@8000 hubs / cov | 13 / 1.0 | soak R1 |
| Security \(\sigma_{\mathrm{sast}}\) | 0.992 | soak |
| Quest loci top \(\sigma\) under R4 | −0.36 | soak |
| Ranking gap \(\sigma_{\mathrm{sast}}-\sigma_{\mathrm{loci0}}\) | **1.352** | soak |
| Mask shrink payments (4 secrets → `#CRED_xxxxxx`) | ≈109 B | fixture math |
| Mask shrink ledger | ≈83 B | fixture math |

Land reply-cap identity used today:

\[
\begin{aligned}
B_{\min}^{\mathrm{adv}} &= H + M = 3600 \\
\mathrm{reply\_cap}(B) &= \max(M,\ B - H) \\
\mathrm{land\_cap}(B) &= \max(1,\ \lfloor \phi B \rfloor)
\end{aligned}
\]

Platform clamp (outer) uses the **full JSON** including `schema_prefix`:

\[
\mathrm{clamp}(B):\quad \mathrm{original\_tokens}(JSON) \le B
\]

Land layer sets inner `"clamped": false` whenever hubs fit `reply_cap`. That is the R8 dual-signal.

---

## 1. Closed-form fixes per bug

### R8 + R10 — Budget honesty (same equation)

**Root cause:** \(H=2200\) underestimates first-emit overhead. Soak shows \(O\approx 2959\). So for first land:

\[
B_{\mathrm{need}} \ge O + L_{\mathrm{body}} \approx 2959 + 782 = 3741
\]

At \(B=3600\): land thinks OK (`reply_cap=1400`, body 782), platform clamps (3741>3600).  
At \(B\in[3400,3500]\): eviction empties hubs; error still cites \(B_{\min}^{\mathrm{adv}}=3400\) → R10 lie.

**Optimal policy (choose one; prefer A+C):**

| Opt | Formula | Effect |
|-----|---------|--------|
| **A (clamp exempt)** | Clamp budget \(B' = B + \mathbf{1}_{\mathrm{schema\_emitted}}\cdot T_{\mathrm{schema}}\) | Outer/inner clamp agree; preserves agent \(B=3600\) intent for body |
| **B (raise H)** | Set \(H'=\lceil O\rceil=3000\), \(B_{\min}=H'+M=4200\) | Simple but taxes every land |
| **C (error copy)** | On empty hubs after eviction, refuse with \(B_{\mathrm{suggest}}=\max(B+1,\ \lceil O\rceil+L_{\mathrm{min\_hub}})\) using **measured** sizes, never stale 3400 | Fixes R10 |

**Recommended:** **A + C**. Keep \(H=2200\) as body-planning headroom; clamp accounting adds schema tokens only when `schema_emitted=true`. Error path prints `B_suggest` from actual failed payload size.

Acceptance inequalities:

\[
\begin{aligned}
&\forall B\ge B_{\min}^{\mathrm{adv}}:\ \mathrm{outer.clamped}=\mathrm{inner.clamped} \\
&\mathrm{error}(B)\ \text{never says “raise to }B_{\min}^{\mathrm{adv}}\text{” when }B\ge B_{\min}^{\mathrm{adv}}
\end{aligned}
\]

### R9 — Masking / name integrity

**Model:** Masking shortens secrets by \(\delta\approx 109\) B (payments) before/at parse. If name extraction uses **unmasked** text with **masked** spans (or the reverse), every name after the first secret is left-shifted by the cumulative shrink:

\[
\mathrm{read\_name}(s,e) = \mathrm{text}_{\mathrm{wrong}}[s:e] \Rightarrow \text{“them costs” / “ernal;Initi”}
\]

Edit-by-`node_id` works because it slices **masked** bytes with **masked** spans (`#CRED_b64f99` observed). Name index fails because it looks up the **source** identifier in a tree whose display names were taken from the shifted window → `match_count=0`, `ok=true`.

**Optimal fix:** Single coordinate system.

1. Parse **masked** text only (already intended by CACHE-203).  
2. Persist a `ByteMap: masked↔original` only for edit egress of non-secret spans if needed — **never** for name tokens.  
3. Name index keys = identifiers from masked AST; lookup of `build_client` must hit.  
4. Stream serializer: `name = masked_source[node.name_span]` exclusively.  
5. Honesty: if `name_query` finds 0 but file has a `function_definition` whose raw identifier equals query (pre-mask), return `ok=false` with `masked_parse=true` hint — don’t soft-empty.

Invariant:

\[
\mathrm{comprehend\_name}(v) = \mathrm{edit\_neighborhood\_name}(v) = \mathrm{query\_by\_name}^{-1}(v)
\]

### R11 / R13 — Path redaction

**Measure:** Absolute prefix length \(\ell = |/home/runner/work/tinf/tinf/work|\) appears in \(k\) fields; only `status_path` relativized.

**Fix:** One total function \(R\) applied at MCP egress (same place as clamp):

\[
R(s) = s.\mathrm{strip\_prefix}(plane\_root).trim\_start('/'\) \ \text{or}\ \mathrm{redact\_path}
\]

Apply \(R\) to every string value in the JSON DAG before return (closed-loop, promote-status, heal artifacts). R13 then gets honest relative paths “for free” in failure detail.

### R4 / R12 — Quest hub rehydration

Land@4000 keeps hubs maximizing explore mass under `reply_cap`; security \(\sigma\) is computed later. Ranking gap \(1.352\) with `ok=true` is the honesty bug.

Define for context \(C\):

\[
\mathrm{TopCont}(C) = \arg\max_{c}\sigma(c|C),\quad
\mathrm{HubCover}(C)=\{h\in\mathrm{hubs}: h.\mathrm{continent}\in\mathrm{TopCont}(C)\}
\]

**Policy:**

\[
\begin{aligned}
&\text{if }|\mathrm{HubCover}(C)|=0: \\
&\quad\text{either rehydrate }\ge 1\text{ hub from }\mathrm{TopCont}(C)\text{ (swap lowest-}\sigma\text{ explore hub)} \\
&\quad\text{or refuse: }ok=false,\ reason=hubs\_missing\_for\_context
\end{aligned}
\]

Cost: one hub swap ≤ ~3–200 stream tokens (sast hub was 3 tokens in soak) — cheaper than wrong quest.

### R3 — Dry-run counters

State machine: `persisted=false ⇒ applied=0` (already). Extend:

\[
\begin{aligned}
&\texttt{planned\_replaced} := \texttt{replaced},\quad
\texttt{replaced} := \mathbf{1}_{\mathrm{persisted}}\cdot\texttt{planned\_replaced} \\
&\text{same for }edited/excised/injected
\end{aligned}
\]

Or zero `replaced/edited` when `!persisted`. Keep `planned_*` for agents that need intent size.

### R5 — Stale orphans

Identity key \(k=(object\_id,\ alloc\_hash)\). On refresh:

\[
\mathrm{session}[k] \leftarrow \mathrm{fresh}[k]\quad\text{(upsert, not append)}
\]

Expose both:

\[
\texttt{fresh\_orphan\_count}=|\mathrm{fresh}|,\quad
\texttt{session\_orphan\_count}=|\mathrm{session}|
\]

Soak: fresh=1, session grew 1→2→3 without dedupe.

### R6 / R7 — Apply staging UX + durable plane mirror

Error template (structured fields, not prose-only):

```text
ok=false
path=<req>
allowlist=[".symbotree/**","artifacts/**"]
hint="stage with workspace.fs.read then apply; samples/** always denied on session plane"
```

**R7 durable path (optimized; no allowlist widen):**

\[
\begin{aligned}
\mathrm{plane\_persisted}(p)
  &= \mathbf{1}_{\mathrm{allowlist}(p)}\cdot\mathbf{1}_{\mathrm{fallback}} \\
\mathrm{persisted}
  &= \mathrm{plane\_persisted}\ \text{(session surgery stamp)} \\
\mathrm{crates/\ast}\ &\text{admitted surgery: session-pending only}
\end{aligned}
\]

Fixture under `.symbotree/fixtures/raw_sql.c` + plane fallback ⇒ dry-run→apply
without `workspace.fs` staging, while `samples/**` stays denied.

---

## 1b. Floor residual (post-#175)

Live plane after B0–B4: land@3600 could still empty hubs when density eviction
left one expensive hub whose JSON envelope ≈1371 > `reply_cap` at tight budgets.
Keep \(H=2200\) (A already shipped); raise \(M:1200\to1400\) so
\(B_{\min}^{\mathrm{adv}}=3600\), and replace terminal eviction with
**fit-preserving bank swap**:

\[
\begin{aligned}
&\text{density-evict while }|hz|>1 \\
&\text{if last hub overflows: }hz\leftarrow\{\arg\min_{h\in\mathrm{bank}}\mathrm{stream}(h):\ \mathrm{tokens}(\mathrm{build}(\{h\}))\le\mathrm{reply\_cap}\}
\end{aligned}
\]

Stamp `measured_land_floor_tokens` / `advertised_land_floor_tokens` on success
so agents never treat \(H+M\) as the sole operable floor when envelope > \(M\).

### R14 — Travel KPI

Today \(\eta = dest\_continent\_stream / Travel\_tokens \approx 168536/109 \Rightarrow\) reduction_ratio≈0.999. That’s TravelEfficiency, not pack reduction.

Rename / split:

\[
\texttt{travel\_efficiency}=\eta,\quad
\texttt{reduction\_ratio}\ \text{omitted or NaN for travel}
\]

---

## 2. Optimized path (dependency + value density)

Value density \(v = I / (E\cdot(1+0.2R))\) from soak severity × estimated edit surface:

| Batch | IDs | Why together | \(v\) signal |
|-------|-----|--------------|--------------|
| **B0** | R11 | One egress `R(·)` walk; unblocks redaction honesty | highest vd, tiny E |
| **B1** | R8+R10 | Same budget equation; clamp exempt + suggest | closes P1 dual-signal |
| **B2** | R9 | Masking coordinate system; largest integrity win | P1, higher E |
| **B3** | R4+R12 | Quest hub rehydrate/refuse | ranking honesty |
| **B4** | R3,R5,R6,R7,R13,R14 | P3 counter/dedupe/copy/KPI | cheap cleanup |

**Critical path length:** B0∥B1 → B2 → B3 → B4 (B0 and B1 parallelize).  
**Do not** raise `H` to 3000 globally if A (clamp exempt) ships — saves ~800 tokens/tax per land.

Pareto choice: **A+C over B** for budget; **rehydrate-1-hub over always-refuse** for quest (sast hub costs ~3 tokens).

---

## 3. Acceptance vector (numeric gates)

| Gate | Inequality |
|------|------------|
| G1 | land first-emit @3600: `outer.clamped == payload.clamped` |
| G2 | land @3400 empty-hub error: message contains suggest \(>3400\), not “≥3400” |
| G3 | `query_ast_node(name=build_client)` on payments → `match_count≥1` |
| G4 | comprehend payments retains `func build_client` (not `them costs`) |
| G5 | closed-loop JSON: zero matches of `/home/runner/work/` |
| G6 | land@4000 → security quest: `loci[0].continent=symbotree-sast` **or** `ok=false` with `hubs_missing_for_context` |
| G7 | surgery dry_run: `applied=0` and (`replaced=0` or `planned_replaced` present) |
| G8 | 3× trace then list: `fresh_orphan_count=1`, `session_orphan_count=1` after dedupe |

---

## 4. Follow-up prompt

Copy/paste to a fix agent:

```text
You are fixing CLOUD-1611 adversarial soak findings on Symbotree private-plane.
Architecture + numeric gates: docs/project-files/06-cloud-hosted/CLOUD-1611-math-fix-path.md
Soak evidence: docs/project-files/06-cloud-hosted/CLOUD-1611-adversarial-soak-p3.md

Hard denies:
- Do not widen AUTONOMY_EDGE_TOOLS / put pack_context on public autonomy-edge
- Do not set SYMBOTREE_ALLOW_TOOLS=all on public endpoints
- Prefer dry_run for surgery/closed-loop; never force-push main
- Do not invent green KPIs; hit the numeric gates below

Ship in this order (parallelize only where noted):

### Batch B0 — R11 path redaction (P2)
Apply one relativize/redact function at MCP egress over the full JSON DAG for
run_closed_loop + list_promote_status (detail, pr_artifact_path, sandbox_path,
overseer_artifact, heal artifact_path/queue_path). Gate G5: no /home/runner/work/.

### Batch B1 — R8+R10 budget honesty (P1/P2)  [parallel with B0]
Root math: SCHEMA_HEADROOM=2200 but first-land serialized overhead≈2959 (soak:
land@3600 original_tokens=3741, LAND_tokens=782).
Implement clamp exemption: when schema_emitted, platform clamp compares against
B + schema_prefix_tokens (or strips schema from clamp count). Keep land body
planning on reply_cap = max(M, B-H).
Fix empty-hub error: never say “raise to at least 3400” when B≥3400; suggest
measured minimum (soak operable ~3800) from actual payload sizes.
Gates G1, G2.

### Batch B2 — R9 masking name integrity (P1)
Single coordinate system: parse/index/stream names from masked source only.
query_ast_node(name=build_client|dsn|open_ledger) must hit on secret fixtures.
comprehend must emit func build_client / open_ledger, not comment/connection debris.
edit-by-node_id already correct — do not break #CRED_ egress.
Gates G3, G4.

### Batch B3 — R4+R12 quest hub rehydration (P2)
After quest tint, if top continent for context C has zero hubs, either swap in
≥1 hub from that continent (cheap: sast hub ~3 stream tokens) or ok=false with
hubs_missing_for_context. No more ok=true with σ_sast=0.992 continents and
loci-only explore hubs at −0.36.
Gate G6.

### Batch B4 — P3 leftovers
- R3: zero replaced/edited when persisted=false OR expose planned_* only
- R5: dedupe orphans by (object_id, alloc_hash); stamp fresh_ vs session_ counts
- R6/R7: structured cache-miss error (path, allowlist, stage hint); optional
  .symbotree fixture recipe for durable dry-run→apply demo
- R13: covered if B0 complete; verify force_regression details are relative
- R14: stop calling travel dest_dump ratio reduction_ratio; use travel_efficiency

Verify on live symbotree-private-plane after deploy. Prefer pack_context for
code reads. Update CLOUD-1611 soak notes with before/after gate table only —
no celebration of green paths that fail gates.
```
