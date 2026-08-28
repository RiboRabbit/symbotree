# WORLD-4000 agent prompt pack

Use with WORLD-4000 / WORLD-4001. Not a new MCP tool.

## Goal

Compile a git repo into a **budgeted dual** (WorldCommit + site engrams) so multiple agents can work in parallel under \(B\), leave Merkle trails at loci, and coordinate via **prediction-error gossip** — not chat, not whole-repo pack.

## Do

1. `pack_context` mode=`land` with stable `world_id` / `session_id` and `budget_tokens>=3600`.
2. `roam` focus = **source FILE**, not a directory.
3. Mutations: Fluency rails (query → edit → surgery `dry_run`) under WORLD-3605 leases.
4. After 4002 ships: expect an engram append at the locus; do not write a second copy of source bytes.
5. After 4004 ships: on surprise, roam the surprising file; do not broadcast a team transcript.
6. After 4005 ships: each agent follows its own `next_calls[]` on its 3606 lease; PEG `peg_focus_hints` are roam `focus=` FILE paths, not messages. Do not broadcast a team transcript. Job A (`path::name`) stays query→edit; teammates landing must not steal that tape.
7. `mcp_tools_new=0`. Honour `clamped` / `context_loss` / structured refuse.

## Do not

- Pack the whole repo. Live math: STREAM-304 dual still \(\approx 26.8\times B\) on this tree.
- Re-land every turn (evolve is \(\Delta\)-only).
- Invent `mode=engram` or MCP `mission` / `chat`.
- Claim live \(K=8\) wall-clock from the Phase 0 estimator.
- Widen `autonomy-edge`. Touch maturity weights. L5 auto-merge.

## Cost model (frozen)

\(J=T+50S+200E\). Team \(J_{\mathrm{team}}=\sum J_i+C_{\mathrm{protocol}}\). Prefer PEG \(C=\Theta(K)\) over chat \(C=\Theta(K^2)\).
