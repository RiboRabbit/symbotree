# AGENT-3743 | Observation JSONL + ecc2-shaped eval for future playbook pins

**Status:** implemented (parked harness; not a 21st playbook)  
**Epic:** AGENT-3700 / research WORLD-4010 §3.9, §3.16, §5 ticket AGENT-3743, §7  
**Depends on:** AGENT-3711 Q-load + Cal, AGENT-3722 self-evolution runbook, AGENT-3742 sidecar (`|P|=20`)  
**mcp_tools_new:** 0

Not a new MCP tool. No 21st playbook (`|P|=20≤32` byte-stable). Not a `select_playbook` input. Not Ĵ. Not SGD. No new `pack_context` mode. Fingerprints stay the AGENT-3742 sidecar (byte-stable; not a select input).

---

## 1. Intent

WORLD-4010 §3.9: ECC instincts look like Fluency self-evolution. They are not.

- Fluency `PLAYBOOKS` are a **frozen calibrated catalog** (`maturity_pin_content_hash`, `j_weights_frozen`, `|P|≤32`).
- AGENT-3711: offline \(Q\) is fail-closed unless `SYMBOTREE_MISSION_Q_LOAD=1` **and** Cal passes. Never SGD on the compile path. Never rewrite the maturity pin.
- ECC writes instincts from a background Haiku that reads tool traces. That is an untrusted model writing policy.

**Allowed park (this ticket):** append-only **observation JSONL** (project-hash scoped) whose row schema steals ECC instinct **contracts** not JS: `trigger`, `confidence`, `domain`, `scope`, `evidence`. Rows are observations, not live playbooks.

**Eval (this ticket):** an **ecc2-shaped** harness for a **future** playbook pin (WORLD-4010 §3.16 / §7): SHA-256 of canonical candidate playbook JSON; unique seeds; min-samples; mean-ΔJ vs Ĵ; win-rate; immutable audit rows; rollback of the active **pointer** on failed health / failed Cal. Rebin (in-memory + JSONL), not a port of ecc2 SQLite/TUI.

**Promotion path:** human + Cal via the existing AGENT-3722 runbook. Opt-in only when `SYMBOTREE_MISSION_Q_LOAD=1` **and** Cal passes. CI + default runtime stay fail-closed (`LOAD=0`, Q-load off). A successful pointer set still does **not** mutate `PLAYBOOKS`. A deliberate catalog write from an observation is `catalog_write_forbidden`.

---

## 2. Schema (parked observation)

Committed JSON Schema: `AGENT-3743-observation-schema.json`. Fixture corpus: `AGENT-3743-observation-fixture-corpus.jsonl` (one `project_hash`, unique `seed`s).

| Field | Contract |
|-------|----------|
| `ticket` | `AGENT-3743` |
| `project_hash` | project-scoped hash (ECC analog; fixture is `sha256("AGENT-3743-fixture-project")`) |
| `seed` | unique per project |
| `trigger` | non-empty |
| `confidence` | \(0.3\)–\(0.9\) (ECC CL v2.1 range) |
| `domain` | non-empty |
| `scope` | `project` \| `team` (`user` refused until Q-load exists — WORLD-4010 §3.11) |
| `evidence` | non-empty |

No markdown `ecc.memory.md`. Append-only: `try_rewrite` is `immutable_row`.

---

## 3. ecc2-shaped eval (rebin)

Candidate playbook JSON is canonicalized (sorted keys, compact) and addressed by SHA-256. The parked example digest is:

```text
c28ac4b89a76f486d9f34a776c75c72b196891a00f652d3ce9aa277153d96338
```

Gates (frozen for this ticket):

| Gate | Default |
|------|---------|
| unique seeds | duplicate → `duplicate_seed` |
| min-samples | 8 |
| mean-ΔJ vs Ĵ | ≥ 0 |
| win-rate | ≥ 0.55 |
| Q-load | `SYMBOTREE_MISSION_Q_LOAD=1` else `mission_q_load_off` |
| Cal | `cal_floors_ok` else `mission_q_cal_refuse` |

A passing eval sets the **active pointer** to the candidate digest and records an immutable eval/audit row. Failed health calls `rollback_on_failed_health` and restores the prior pointer. It does **not** claim RL, network evaluators, or auto-rewrite of prompts. It does **not** insert a 21st `PLAYBOOKS` row.

Eval samples fixture: `AGENT-3743-eval-fixture-samples.jsonl`.

---

## 4. Compile-path honesty

`select_playbook` stays \(O(|P|)\) argmin \(\hat J\). Observations and eval scores are not inputs. Default pins: `q_tiebreak_applied=false`. Maturity pin untouched (`5e29a6ec…` / content `57319b31…`). AGENT-3742 sidecar is not regenerated.

---

## 5. Non-goals

21st playbook. Persona playbooks. Auto-evolve / auto-mutate `PLAYBOOKS`. Feed observations into select / Ĵ / Q. Port ECC instinct writer, ecc2 TUI/SQLite, `validate-hooks.js`, AgentShield npm, GateGuard JS, 292-skill import, 68-agent zoo. Host `/compact`. Reopen AGENT-3742 fingerprints, 3741 Face, or 3740 connect/trace. CACHE-4406 MinHash. SCIP. Graphify HTML/wiki. `ecc.memory.md`. New MCP `query_graph` / `god_nodes`. Widen public autonomy-edge. `SYMBOTREE_ALLOW_TOOLS=all`. SGD. Maturity-pin rewrite. L5 auto-merge main.

Ship-later (not this PR): park CACHE-4406 (MinHash file-dedup as retrieval only).

---

## 6. DoD

- [x] Append-only observation JSONL + schema + fixture corpus (project-hash scoped)
- [x] ecc2-shaped eval: digest, unique seeds, min-samples, mean-ΔJ, win-rate, immutable rows, rollback pointer
- [x] Promotion refuses when Cal fails / Q-load off / min-samples unmet; CI never enables Q
- [x] Catalog write from an observation is `catalog_write_forbidden`; `|P|==20≤32`
- [x] Job A / Mut / Ponytail / Council / 3740 travel / 3741 Face / 3742 sidecar unchanged
- [x] `mcp_tools_new=0`; no `god_nodes` on autonomy-edge; maturity pin untouched
- [x] Rust + Python lockstep
