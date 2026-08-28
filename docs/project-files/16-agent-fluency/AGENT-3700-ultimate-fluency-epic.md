# AGENT-3700 | Ultimate Agent Fluency Field

**Status:** Phase 47 closed — AGENT-3714 `gate_pass=true` (tip-local PoA; F10/multi-host/MCP quarantine under unlock-absent; plane tip lag residual)  
**Epic id:** AGENT-3700  
**Catalog phase:** 47 (`next_open(47)=None` on non-fixture F1–F14 gate_pass)  
**Parent lineage:** CTXPACK-1800 → WORLD-3300 E0 → WORLD-3400 E1 → COGARCH-3500..3525 → WORLD-3600 (Phase 46 field) → **this epic turns the field into effortless agent actuation**  
**Out of scope by default:** public `autonomy-edge` widen; `SYMBOTREE_ALLOW_TOOLS=all` on public; silent maturity overwrite; claiming omniscience / full-repo pack; L5 auto-merge without unlock; unbounded online SGD in pack hot path

---

## 0. Assumptions (explicit)

1. **Goal:** agents complete goals in task algebra \(\mathcal{T}\) with near-optimal path cost \(J\), fail-closed admission, and zero false `main` promotion — **without** hand-authoring tool graphs.
2. **“Do anything”** means completeness **relative to \(\mathcal{T}\)** (Nav, Loc, Read\(_e\), Mut\(_k\), New, NonAst, Ver, Prom), not unconstrained string generation.
3. **Cost model frozen from COGARCH-3525:** \(J=\alpha T+\beta S+\gamma E\) with \(\alpha=1,\beta=50,\gamma=200\) unless a ticket re-calibrates with evidence.
4. **Portfolio baseline (proof docket, measured constants):** under assumed job mix 50/20/15/10/5,
   \(\mathbb{E}[J_{\mathrm{opt}}]\approx 787.6\), \(\mathbb{E}[J_{\mathrm{naive}}]\approx 2087.4\), \(\mathbb{E}[\Gamma]\approx 2.65\) — **realized only if agents follow opt playbooks**.
5. **Default ship shape:** library + Cursor skill / orchestrator first; **new MCP tool only if AGENT-3702 proves skill insufficient** (explicit unlock). Prefer `mcp_tools_new=0`.
6. **WORLD-3607 multi-host** remains unlock-gated at runtime; product grant `human_unlock_3523_multi_host_soak` is **GRANTED** for AGENT-3712 (see unlock-grant evidence) — still do not fake two-host proof.
7. **Maturity pin** unchanged unless AGENT-3711 audited retrain path (inherits COGARCH-3522 discipline).

---

## 1. Council verdict

[Master Roadmapper]: Open **one parent epic** with sequenced children. Do not reopen WORLD-3601..3608. Absorb LIVE codegen *capability* (not just honesty) into 3704.

[Systems Architect]: Keep one read surface (`pack_context`) + existing mutators. Mission is a **compiler / façade**, not a second cognitive world.

[Out-of-the-Box Thinker]: Constraint \(B\) + structured refuse + SMT Deny are features. Fluency = minimize decision entropy \(H(a\mid g)\) while preserving Admit∧Verify.

[Applied Mathematician]: Gate on \(\Gamma=J_{\mathrm{naive}}/J_{\mathrm{opt}}\), Admit@k, \(\mathrm{Cov}_K\), \(\mathrm{Cov}_{\mathcal{T}}\), escape rate — not adjectives.

[Algorithmic Master]: Playbook select \(O(|P|)\) with \(|P|\le 32\); knapsack eviction \(\ge\tfrac12\) OPT fractional; evolve \(O(n\log n)\) capped; novel splice parse/print \(O(n_{\mathrm{span}})\); SMT budgeted refuse-on-timeout.

[Cognitive Neuroscientist]: Mission ≈ prefrontal goal issuance; playbooks ≈ basal-ganglia action selection; \(B\) ≈ working-memory capacity; Verify ≈ error monitoring. No STDP in hot path.

[AI/ML Specialist]: Offline \(Q\)/σ tie-break only (3711). Hot-path online SGD forbidden (catastrophic interference risk).

[Senior Developer]: Known `(path,name)` must short-circuit to R3 — land-first is a compiler bug, not exploration.

[QA Architect / Engineer / Specialist]: Every ticket ships unit + integration + soak/evidence JSON; Phase 47 close requires non-fixture PoA; fixture-only cannot set `gate_pass` (WORLD-3405 lesson).

---

## 2. North star (falsifiable)

Ultimate Agent Fluency is achieved iff suite \(\mathcal{F}\) (\(|\mathcal{F}|\ge 100\)) satisfies:

| # | Invariant | Metric / target | Measure |
|---|-----------|-----------------|---------|
| F1 | Path optimality | median \(\Gamma\ge 2.5\); known-symbol median \(\Gamma\ge 6\) | \(J\) harness (extends 3525) |
| F2 | Effortlessness | mission/`next_calls` follow-rate \(\ge 0.95\); happy-path \(E=0\) | scripted agent eval |
| F3 | Decision entropy | first-call optimal rate \(\ge 0.95\) (vs \(\sim 1/8\) random) | eval |
| F4 | Kind coverage | \(\mathrm{Cov}_K=1.0\) on core \(L\times K\) | codegen matrix CI |
| F5 | Novel splice | Admit@1 \(\ge 0.70\); Admit@3 \(\ge 0.90\); Deny⇒rollback \(=1.0\) | splice suite \(N\ge 100\) |
| F6 | Greenfield | create→query→edit roundtrip; evolve `added\ge 1` | decoder+world tests |
| F7 | Non-AST | adapter Verify \(\ge 0.90\); lockfile mutate refuse \(=1.0\) | adapter CI |
| F8 | Coverage schedule | reach `cum_hub_cov\ge 0.45` in \(\le 8\) scheduled turns on 12-hub corpus | live MCP soak |
| F9 | Verify admission | Verify-fail durable apply \(=0\) | closed-loop soak |
| F10 | Promote honesty | false_promote_to_main \(=0\); L5 only under unlock | promote envelopes |
| F11 | Brain safety | maturity sha256 unchanged unless audited; Cal pass | pin check |
| F12 | Edge honesty | mutator denylist intact; no public `ALLOW_TOOLS=all` | allowlist tests |
| F13 | Task completeness | \(\mathrm{Cov}_{\mathcal{T}}\ge 0.95\) on \(\mathcal{F}\) | task-algebra suite |
| F14 | Snapshot reuse | null-delta evolve never re-land; \(\Gamma\gtrsim 20\) vs re-land | world tests |

**End-state FAIL if:** agents must hand-author tool graphs for \(>20\%\) of \(\mathcal{F}\); median \(\Gamma<1.2\); fluency requires raising \(B\) / disabling SMT / widening edge; or false main write.

### Formal core

\[
J=\alpha T+\beta S+\gamma E,\quad
p^\star=\arg\min_{p\in P(g)}\hat J_p,\quad
\Gamma=\frac{J_{\mathrm{naive}}}{J_{\mathrm{opt}}}
\]

\[
\mathcal{T}=\{\mathrm{Nav},\mathrm{Loc},\mathrm{Read}_e,\mathrm{Mut}_k,\mathrm{New},\mathrm{NonAst},\mathrm{Ver},\mathrm{Prom}\}
\]

\[
\mathrm{Actuate}(k)=\begin{cases}
G(\ell,k,\mathrm{ctx}) & k\in K_{\mathrm{templates}}\\
\mathrm{RoundTrip}\circ\mathrm{ParseIR} & k=\texttt{ast\_splice\_v1}\\
\mathrm{Refuse} & \text{otherwise}
\end{cases}
\]

Complexity retained: select \(O(|P|)\); Evict\(_B\) \(O(n\log n)\); evolve never full re-land; splice \(O(n_{\mathrm{span}})\); SMT deadline ⇒ Deny (not soft-admit).

---

## 3. Dependency graph (done vs this epic)

```text
CTXPACK-1802 session economics          ✅ (break-even 2263; session −49.3%)
WORLD-3302..3305 land/roam/travel/evolve ✅ (LAND*/B≤0.35; patch/B≤0.05)
COGARCH-3501 homeostasis                ✅
COGARCH-3512..3522 plasticity stack     ✅ (often plasticity_disabled)
COGARCH-3525 tool-use standard + J      ✅ (Job A Γ=8.64 live)
WORLD-3600..3608 field                  ✅ (3607 unlock-absent; L5 forbidden)
LIVE-0010 codegen honesty               ✅ refuse shape — capability absorbed by AGENT-3704
─────────────────────────────────────────
Mission compiler / skill                ✅ AGENT-3702
**Playbook CI gate realizing E[Γ]**         ✅ AGENT-3703
Kind catalog Cov_K=1                    ✅ AGENT-3704
Greenfield FileRoot                     ✅ AGENT-3705
Novel splice rail                       ✅ AGENT-3706
Non-AST adapters                        ✅ AGENT-3707
Scheduled E∞ coverage                   ✅ AGENT-3708
Verify-on-apply bundle                  ✅ AGENT-3709
L5 gated promote                        ✅ AGENT-3710 (unlock-gated; plane unlock-absent quarantine)
Offline Q/σ mission                     ✅ AGENT-3711 (offline-proven; not soak/live)
Fleet fluency under multi-host          ✅ AGENT-3712 (unlock granted tip-local; live plane residual; live_multi_host_claimed=false)
Task algebra suite                      ✅ AGENT-3713
PoA / phase 47 close                    ✅ AGENT-3714 (gate_pass=true; next_open(47)=None; F10/multi-host/MCP quarantine)
Fluency Mut playbook Full               ✅ AGENT-3715 (`mutate_via_template`; Ĵ=270; Job A non-regress; catalog stays closed)
Fluency comprehend known file           ✅ AGENT-3716 (pack FILE without land; improve-fluency explores; `next_open(47)` stays None)
Fluency continuation                    ✅ AGENT-3717 (`--last-reply` unique next call; refuse-as-playbook; Phase 50; `next_open(47)` stays None)
Fluency named-miss continuation         ✅ AGENT-3718 (LIVE-0005 miss → comprehend; `advance` not fake `bind_edit`; `next_open(47)` stays None)
Fluency Ponytail implement              ✅ AGENT-3719 (`ponytail_implement` Ĵ=240; reuse query+comprehend; Job A / Mut / explore non-regress; `mcp_tools_new=0`)
```

---

## 4. Child tickets (build order)

Preferred ship shapes: ADR freeze → mission realizes known \(J\) → actuation rails → adapters/coverage → verify/promote → learning → fleet → suite → PoA.  
**Zero new MCP tools/modes by default.**

### AGENT-3701 — ADR + gap matrix + \(J\) portfolio freeze

| | |
|--|--|
| **Builds** | Architecture ADR; inventory shipped vs gap; freeze \(J\) weights + portfolio mix; non-goals; maps F1–F14 |
| **Deps** | none (reads main + 3525/3600 evidence) |
| **Claim** | Fluency is realizing \(\mathbb{E}[\Gamma]\approx 2.65\) via compiler+actuation, not a new world mode |
| **Metric** | ADR accepted; gap matrix covers F1–F14; `mcp_tools_new=0` stated |
| **Gate** | ADR merged before daemon/feature code in 3702+ |
| **QA** | doc review; catalog phase 47 tickets present; regression list 3508–3608 |

### AGENT-3702 — Mission compiler (skill + orchestrator)

| | |
|--|--|
| **Builds** | `SelectPlaybook(g)` + `MissionStep` state machine; Cursor skill / `symbotree_orchestrator` API emitting `next_calls[]`, `J_estimate`, `stop_when`, `recovery_hint`; **no new MCP tool** unless unlock `human_unlock_3702_mcp_mission` |
| **Deps** | 3701; COGARCH-3525 `agent_tool_paths` |
| **Claim** | Deterministic select \(O(\|P\|)\) realizes \(J_{\mathrm{opt}}\) rows; known `(path,name)` never lands first |
| **Mechanism** | Working-memory capacity limit → emit one next action (basal-ganglia analogue), not 15 parallel choices |
| **Metric** | follow-rate \(\ge 0.90\) Phase-0; known-symbol land-skip rate \(=1.0\) on fixture; first-call optimal \(\ge 0.95\) |
| **Gate** | unit + scripted eval green under LOAD=0 |
| **QA** | blank goal refuse; force_playbook override; land-on-known-symbol = fail |

### AGENT-3703 — Playbook DAG expansion + \(J\) harness CI gate

| | |
|--|--|
| **Builds** | Expand \(P\) to cover Nav/Loc/Mut/New/SAST/Heal/Resume; CI asserts \(J_{p^\star}\le J_{\mathrm{naive}}\cdot\tfrac13\) on known-symbol; explore \(\Gamma\ge 1.5\) suite-median |
| **Deps** | 3702 |
| **Claim** | Harness prevents regression to naive land-everything (\(\Delta J\le -1000\) class) |
| **Metric** | Job A \(\Gamma\ge 6\); suite median \(\Gamma\ge 2.0\) Phase-1; flakiness \(=0\) under LOAD=0 |
| **Gate** | `harness_optimal_beats_naive` CI green |
| **QA** | heavy-roam outlier (live \(T=853\)) must not flip suite median; record per-job \(T,S,E\) |

### AGENT-3704 — Kind catalog completeness (\(\mathrm{Cov}_K=1\))

| | |
|--|--|
| **Builds** | Local codegen templates for core kinds × `{c,cpp,java,js,python,rust}` including Rust `parameterized_query` / `secure_copy` / documented set; structured refuse otherwise |
| **Deps** | 3701; decoder surgery; LIVE-0010 honesty retained |
| **Claim** | Admit@1 \(=1-\varepsilon\) for \(k\in K_{\mathrm{core}}\), \(\varepsilon\le 0.01\) |
| **Complexity** | splice \(O(\|\mathrm{span}\|)\); fidelity sibling byte-exact |
| **Metric** | \(\mathrm{Cov}_K=1.0\); golden compile pass rate \(\ge 0.99\) |
| **Gate** | matrix CI + dry_run/apply sandbox on fixtures |
| **QA** | missing kind → `language_unsupported_codegen`; no silent empty apply |

### AGENT-3705 — Greenfield FileRoot / CrateRoot Inject

| | |
|--|--|
| **Builds** | Synthetic anchors \(H_{\mathrm{file}}\), \(H_{\mathrm{crate}}\); Inject/Replace empty module; WorldCommit records created paths |
| **Deps** | 3704 (templates or splice for body) |
| **Claim** | \(\mathrm{New}\equiv\mathrm{Inject}(H_{\mathrm{file}})\); evolve sees Added; `never_reland` holds |
| **Metric** | create→query→edit roundtrip 100% on fixture; evolve `delta_kinds.added\ge 1` |
| **Gate** | decoder + world integration tests |
| **QA** | path escape refuse; overwrite existing without lease refuse (3605) |

### AGENT-3706 — Novel splice rail `ast_splice_v1`

| | |
|--|--|
| **Builds** | IR → CST → round-trip structural hash check → SMT gate → splice; repair loop ≤3 |
| **Deps** | 3704; ENGINE-402/403; DECODER-501..504 |
| **Claim** | No closed-form Admit rate — **estimation protocol** with \(N\ge 100\); targets Admit@1\(\ge 0.70\), Admit@3\(\ge 0.90\) |
| **Complexity** | parse/print \(O(n_{\mathrm{span}})\); SMT deadline \(D\) ⇒ Deny |
| **Metric** | suite JSON; rollback on Deny \(=100\%\); `applied` never true on Deny |
| **Gate** | suite green + soak under SMT budget |
| **QA** | malformed IR refuse; trivia-only drift; anchor-violating splice Deny |

### AGENT-3707 — Non-AST adapter lattice

| | |
|--|--|
| **Builds** | YAML/JSON RFC6902 (or equiv) + schema verify; Markdown section splice by heading hubs; **lockfile mutate refuse**; unify \(c_m\) into knapsack |
| **Deps** | 3702 (playbooks); Evict_B unchanged |
| **Claim** | \(\sum c(v)\le B\) still holds with media costs; lockfile refuse rate \(=1.0\) |
| **Metric** | adapter Verify \(\ge 0.90\); lockfile attempts refused 100% |
| **Gate** | adapter CI + one live MCP non-AST job |
| **QA** | invalid JSON patch; missing schema; path traversal |

### AGENT-3708 — Scheduled E∞ coverage (soak-then-act)

| | |
|--|--|
| **Builds** | Mission option forcing unseen hubs until `cum_hub_cov\ge\phi` or \(\bar L_t>\tau_L\); fix live stall where roam did not lift cov |
| **Deps** | 3702; COGARCH-3514; homeostasis |
| **Claim** | Under \(\varepsilon\)-progress per scheduled turn, \(\mathbb{E}[T]\le (\phi-c_0)/(\varepsilon p)\); on 12 hubs \(\phi=0.45\) ⇒ ≤8 turns if \(p\approx 1\) |
| **Metric** | live soak reaches \(\phi\) in \(\le 8\) turns; honesty `meets_floor` |
| **Gate** | MCP soak evidence JSON |
| **QA** | overload \(\bar L\) aborts soak honestly; no fake cov via double-count |

### AGENT-3709 — Verify bundle fail-closed on apply

| | |
|--|--|
| **Builds** | compile/test/SAST (as applicable) admission before durable `applied=true`; wire closed-loop |
| **Deps** | 3704–3706; AUTONOMY-1506 |
| **Claim** | \(\Pr[\text{bad bytes on disk}]=p_b\cdot\Pr[\mathrm{Verify\,miss}]\to 0\) under fail-closed |
| **Metric** | escape rate \(=0\) on soak; force_regression rollback \(=1.0\) |
| **Gate** | closed-loop demo + soak |
| **QA** | dry_run never writes; partial verify failure refuses apply |

### AGENT-3710 — L5 promote path (human / PoA gated)

| | |
|--|--|
| **Builds** | `promote_ready` pipeline; lease+OVERSEER; **no auto-merge** without `human_unlock_3710_l5` |
| **Deps** | 3709; WORLD-3604/3608; unlock artifact |
| **Claim** | false_promote_to_main \(=0\); sandbox heal success \(\ge 0.95\) |
| **Metric** | unlock-absent ⇒ L5 refused; unlock-present soak documented |
| **Gate** | unlock + evidence — **do not fake** |
| **QA** | fixture-only cannot set promote_ready (3405) |

### AGENT-3711 — Offline mission \(Q\) / σ tie-break

| | |
|--|--|
| **Builds** | Batch fit \(Q(s,o)\) from soak traces; σ softmax tie-break among near-\(\hat J\) playbooks; Cal gate; pin rotate per 3522 |
| **Deps** | 3703; COGARCH-3522; plasticity fail-closed defaults |
| **Claim** | +5pp mission success at same \(J\) budget on held-out; **no hot-path SGD** |
| **Complexity** | offline \(O(nd^2+d^3)\) class fit; inference \(O(d)\), \(d\le 40\) |
| **Metric** | A/B soak; Cal floor; maturity unchanged unless audited |
| **Gate** | Cal + human promote_ready for weight pin |
| **QA** | LOAD=0 / PLASTICITY=0 fail-closed in CI |

### AGENT-3712 — Multi-host fluency soak (residual)

| | |
|--|--|
| **Builds** | Reuse WORLD-3607 transports; prove mission+WorldCommit bit-identity across hosts under unlock |
| **Deps** | 3702; WORLD-3607 unlock; sticky/3520 |
| **Unlock** | `human_unlock_3523_multi_host_soak` **GRANTED** (product_owner; see `AGENT-3712-unlock-grant-evidence.json`) — runtime still requires env/artifact |
| **Claim** | Same-tenant `sync_bit_identical` (or documented LWW); cross-tenant leakage \(=0\) |
| **Metric** | two-host proof JSON; unlock-absent path still tested for honesty |
| **Gate** | unlock present + two-host evidence — **do not fake** live plane hosts |
| **QA** | peer absent refuse; redeploy lag controls |
| **Status** | **live_proven_post_redeploy** (PR #285 tip `d2ce882`; plane unlock absent; `live_multi_host_claimed=false`) |

### AGENT-3713 — Task algebra suite \(\mathcal{F}\) + \(\mathrm{Cov}_{\mathcal{T}}\)

| | |
|--|--|
| **Builds** | Published \(\mathcal{F}\) with \(\ge 100\) goals spanning all atoms; measure \(\mathrm{Cov}_{\mathcal{T}}\) |
| **Deps** | 3702–3709 minimum; 3710/3712 optional rows marked unlock-gated |
| **Claim** | Completeness relative to \(\mathcal{F}\); \(\mathrm{Cov}_{\mathcal{T}}\ge 0.95\) |
| **Metric** | suite JSON; per-atom pass rates; \(J\) distribution |
| **Gate** | suite green under LOAD=0 |
| **QA** | flakiness rate \(\le 1\%\); quarantine unlock-gated rows |
| **Status** | **live_proven_post_redeploy** (PR #287 tip `c374454`; plane unlock defaults absent; multi-host claim stays 3712 residual) |

### AGENT-3714 — End-state PoA + catalog Phase 47 close

| | |
|--|--|
| **Builds** | Aggregate F1–F14 gate; update living-brain / ultimate-epochs; `next_open(47)=None` only if gate_pass |
| **Deps** | 3703–3709 required; 3710–3712 optional with honesty posture |
| **Claim** | “Ultimate fluency arrived” iff non-fixture gate_pass |
| **Metric** | `gate_pass` true/false + evidence; L5/multi-host claimed only if unlocked |
| **Gate** | explicit product review of gate JSON |
| **QA** | fixture-only lift cannot set gate_pass |
| **Status** | **implemented** — `gate_pass=true` tip-local (F10/multi-host/MCP `quarantine_unlock_absent`; plane tip lag vs `9d186a3`; `live_multi_host_claimed=false`; `next_open(47)=None`) |

### AGENT-3715 — Fluency Mut playbook Full (`mutate_via_template`)

Follow-on after Phase-47 close. Does **not** reopen `next_open(47)`. Product name: **Fluency**.

| | |
|--|--|
| **Builds** | Graduate `mutate_via_template` Full; `next_calls` = query → edit-pack → `execute_ast_surgery` K_core dry_run |
| **Deps** | AGENT-3704 Cov_K; AGENT-3702/3703 compiler; Job A Γ harness |
| **Claim** | Kind-token Mut without stealing Job A (`edit path::name` stays Ĵ=220); `mcp_tools_new=0` |
| **Metric** | Ĵ=270; land_emitted=false on Mut; suite `f-mut-template-00` expect_ok |
| **Gate** | Job A Γ non-regress; `parameterize SQL helper` stays locate_edit; `heal_off_by_one` does not steal heal_queue_drain |
| **QA** | exact kind tokens only (`parameterized_query`, not substring `parameterize`) |
| **Status** | **implemented** (catalog closed; no public edge widen; no L5 flip) |

### AGENT-3716 — Fluency comprehend known file + product-ask initiation

Follow-on after AGENT-3715 / comprehend-intent. Does **not** reopen `next_open(47)`.

| | |
|--|--|
| **Builds** | `comprehend_known_file` Full Ĵ=80; `crates/` word-boundary; improve-without-path explores; Read verbs on `path::name` locate+comprehend |
| **Deps** | AGENT-3715; #310/#311 comprehend-intent |
| **Claim** | `"Can we improve the fluency feature"` compiles; FILE-without-`::name` never lands; Job A/Mut non-regress |
| **Metric** | Ĵ=80 pack-one-file; land_emitted=false on `crates/…/*.rs` Reads; follow-rate 1.0 |
| **Gate** | Job A Γ non-regress; Mut kind tokens; `mcp_tools_new=0` |
| **Status** | **implemented** (catalog closed) |

### AGENT-3717 — Fluency continuation (refuse-as-playbook)

Follow-on after AGENT-3715/3716. Does **not** reopen `next_open(47)`. Phase 50.

| | |
|--|--|
| **Builds** | `compile --last-reply`: bind query→edit, narrow clamp, lower threshold on `context_loss`, emit `recovery_hint.next_call`; refuse `same_payload_retry` |
| **Deps** | AGENT-3702/3703 compiler; AGENT-3715 Mut rail; AGENT-3716 comprehend initiation |
| **Claim** | After turn 1, \(H(a\mid g,R)\) collapses to one unique call; \(E=0\) vs same-payload retry; Job A without `last_reply` non-regress; `mcp_tools_new=0` |
| **Metric** | bind_edit Ĵ=20; clamp drops to 1 path; context_loss 80→60; known-symbol land refuse |
| **Gate** | Job A Γ non-regress; `|P|≤32`; maturity pin unchanged |
| **QA** | never retry same fingerprint; never land on known `path::name` |

### AGENT-3718 — Fluency named-miss continuation

Follow-on after AGENT-3717. Does **not** reopen `next_open(47)`. Phase 50.

| | |
|--|--|
| **Builds** | LIVE-0005 `ok=true not_found=true` → `pack_context` comprehend on `path`; unbound planned edit → same; non-edit steps `continuation_kind=advance` |
| **Deps** | AGENT-3717 continuation rail; LIVE-0005 named-miss honesty |
| **Claim** | Named miss keeps \(E=0\) (no placeholder edit); Job A bind_edit with real hash non-regress; `mcp_tools_new=0` |
| **Metric** | named_miss Ĵ=20; comprehend path bound; hash absent; advance → `run_closed_loop` dry_run |
| **Gate** | Job A Γ non-regress; `|P|≤32`; maturity pin unchanged |
| **QA** | never emit `<H_node_from_query>` after `not_found`; never land on named miss |
| **Status** | **implemented** (catalog closed) |
| **Status** | **implemented** |

---

## 5. Parallel hygiene (track explicitly; not silent)

| ID | Note |
|----|------|
| LIVE-0010 | Honesty shipped; **capability** owned by AGENT-3704 |
| WORLD-3607 | Unlock-gated multi-host; AGENT-3712 implemented (live plane residual) |
| L5 | Forbidden until AGENT-3710 unlock |
| Edge denylist | Regression tests every phase (F12) |
| `context_loss` | Never reason when true (R4b) — harness assert |
| Plasticity default-off | 3711 must not enable in CI without pins |
| R3 short-circuit | 3702/3703 fail if land prepended on known symbol |

---

## 6. Phased delivery (roadmap)

### Phase 0 — Charter freeze
**Build:** this epic + catalog phase 47 stubs + prompt pack + ultimate-epochs pointer.  
**Claim:** product ask opens fluency without inventing a second world.  
**Metric:** docs merged; tickets `pending`.  
**Gate:** AGENT-3701 ADR start.

### Phase 1 — Mission realizes known \(J\) (3701–3703)
**Build:** ADR + mission skill/orchestrator + harness CI.  
**Claim:** known-symbol \(\Gamma\ge 6\); land-skip \(=1\); follow-rate \(\ge 0.90\).  
**Derivation:** inherits 3525 Job A \(\Delta J=-1680\); portfolio \(\mathbb{E}[\Gamma]\approx 2.65\) when playbooks followed.  
**Gate:** harness + eval green.

### Phase 2 — Actuation rails (3704–3706)
**Build:** templates + FileRoot + novel splice.  
**Claim:** \(\mathrm{Cov}_K=1\); Admit@3\(\ge 0.90\); greenfield roundtrip.  
**Gate:** matrix + splice suite.

### Phase 3 — Media + coverage (3707–3708)
**Build:** adapters + scheduled soak.  
**Claim:** lockfile refuse \(=1\); \(\phi=0.45\) in \(\le 8\) turns.  
**Gate:** adapter CI + MCP soak JSON.

### Phase 4 — Verify / promote (3709–3710)
**Build:** verify bundle; L5 unlock-gated.  
**Claim:** escape \(=0\); false main \(=0\).  
**Gate:** closed-loop soak; unlock honesty.

### Phase 5 — Learning + fleet (3711–3712)
**Build:** offline \(Q\); multi-host fluency residual.  
**Claim:** +5pp @ same \(J\); bit-identical iff tip match.  
**Gate:** Cal + unlock rules.

### Phase 6 — Suite + PoA (3713–3714)
**Build:** \(\mathcal{F}\); phase close.  
**Claim:** F1–F14 gate_pass on non-fixture evidence.  
**Gate:** product review; `next_open(47) is None`.

### Final falsification (Phase 6 close)
**Achieved:** F1–F14 all true on published evidence.  
**Not achieved:** median \(\Gamma<1.2\); follow-rate \(<0.8\); any false main; edge widen; or omniscience claim.

---

## 7. Stress-test of this epic

| Break | Mitigation |
|-------|------------|
| Mission emits land on known symbol | 3702 QA hard-fail; \(\Delta J\ge +1154\) detected |
| Heavy roam collapses explore \(\Gamma\) | 3703 suite-median + hub cap |
| Novel splice Admit@1 low | Repair@3; fall back to template/human; do not disable SMT |
| Greenfield without leases | 3605 refuse; 3705 QA |
| “Do anything” includes product design | Outside \(\mathcal{T}\); suite marks N/A — do not inflate \(\mathrm{Cov}_{\mathcal{T}}\) |
| **Simpler wins** | Bare `query_ast_node`→`edit`→template Replace for known symbol — mission must equal that path’s \(J\), not wrap land |

**[Ultra-Realistic Creative — illustrative]:**  
Goal: “parameterize SQL in `.symbotree/fixtures/raw_sql.c`”.  
Mission `next_calls`: query(name) → edit(hash,node_id) → surgery(dry_run) → verify.  
\(J\sim O(10^2)\)–\(O(10^3)\). Land (1104 tok) is pure tax — if emitted, 3702 fails gate.

---

## 8. Evidence pointers (inputs, not re-litigation)

- COGARCH-3525 path matrix (Job A \(\Gamma=8.64\); explore \(\Delta J=-1071\); navigate refuse tax \(\Delta J=-500\))
- CTXPACK-1802 session_reduction \(0.493\); break-even raw \(2263\)
- WORLD-3302 LAND\*/\(B=0.2457\); WORLD-3305 patch/\(B=0.00125\)
- WORLD-3405 travel \(\overline{\eta}=580.57\)
- Live 2026-08-12: land \(T=1104\), roam `world.rs` \(T=853\), cum_hub_cov stall \(0.167\) without schedule
- Proof docket portfolio \(\mathbb{E}[\Gamma]\approx 2.65\)

---

## 9. Catalog / docs wiring

| Artifact | Path |
|----------|------|
| Epic | `docs/project-files/16-agent-fluency/AGENT-3700-ultimate-fluency-epic.md` |
| Prompt pack | `docs/project-files/16-agent-fluency/AGENT-3700-agent-prompt-pack.md` |
| ADR (3701) | `docs/project-files/16-agent-fluency/AGENT-3701-ultimate-fluency-adr.md` |
| Catalog | `agents/tickets.yaml` phase **47** |
| Epochs handoff | `docs/project-files/14-world/WORLD-3300-ultimate-epochs.md` |
