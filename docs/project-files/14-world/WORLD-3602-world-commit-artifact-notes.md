# WORLD-3602 | Durable WorldCommit artifact — implementation notes

**Status:** Implemented (PoC)  
**Epic:** WORLD-3600 / Phase 46  
**Depends on:** WORLD-3601 (Accepted; schema freeze)  
**Evidence:** [`WORLD-3602-world-commit-artifact-evidence.json`](./WORLD-3602-world-commit-artifact-evidence.json)

## Intent

Ship durable persist/load only. Does **not** re-litigate WORLD-3601 schema.

## Schema (unchanged from 3601 D1)

Path: `.symbotree/world/<world_id>/commit.json`  
`schema: symbotree-world-commit-v1`

Normative fields: `git_sha`, `H(S)`, optional `sticky` / `plastic` / `leases[]`.

**Erratum (clarifying, not redesign):** the epic’s “optional Merkle object” is implemented as an embedded `working_set` (horizon / hub_bank / continents loci + stream marker bodies). This is the minimal rehydrate payload required for bit-identical \(H(S)\) — **not** a fork of source trees.

## Law

\[
\mathrm{reload}(\mathrm{WorldCommit})=\mathrm{bit\text{-}identical}\ H(S)
\quad\text{iff}\quad
\mathrm{git\_sha}=\mathrm{tip} \land \mathrm{parse\_ok}
\]

Mismatch / corrupt / absent ⇒ cold land + honesty fields (3603 will automate evolve-on-tip).

## Complexity

| Op | Bound |
|----|-------|
| persist | \(O(\|S\|)\) |
| load | \(O(\|S\|)\) |
| `git_sha` compare | \(O(1)\) |

## Persist points

- cold `land` (after atlas build)
- `evolve` (after \(H(S)\) ratchet)
- `merge` (natural write after same-tenant ⊔)

Load on `land` when registry miss, no sticky focus, and tip matches.

## Non-goals (honored)

3603–3608, new MCP tool/mode, edge widen, L5, maturity mutate, multi-host claim.

## Next

**WORLD-3603** — Repo → World sync (git Δ → evolve → WorldCommit).
