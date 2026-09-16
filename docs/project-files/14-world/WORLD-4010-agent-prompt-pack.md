# WORLD-4010 → WORLD-4011 agent prompt pack

Ready-to-copy Cloud Agent / Cursor prompt after WORLD-4010 research. Not a new MCP tool.

Paste the block in **§ Copy-paste prompt** as the entire next-agent task. That agent implements **WORLD-4011 only** unless the user expands scope.

Research: [`WORLD-4010-ecc-graphify-research.md`](./WORLD-4010-ecc-graphify-research.md)  
Reuse site: `CachedAsgEdge` in `crates/symbotree-cache/src/lib.rs` (PARSER-104 `edges` table already has `from_path` / `to_path` / node ids)

---

## Copy-paste prompt

```text
You are implementing WORLD-4011 (first ship from WORLD-4010 ECC+Graphify research).

Read, in order, then stop reading more docs until you have packed the reuse sites:
1. docs/project-files/14-world/WORLD-4010-ecc-graphify-research.md
2. docs/project-files/14-world/WORLD-4011-cross-file-edge-honesty.md
3. docs/project-files/14-world/WORLD-4010-agent-prompt-pack.md (this file’s Do / Do not)

This is Ponytail implement: query_ast_node → pack_context mode=comprehend on the reuse FILE. Never land. Never execute_ast_surgery first. mcp_tools_new=0.

Cost model (frozen): J = T + 50S + 200E.

## Goal (WORLD-4011 only)

Give pack_context roam / quest / travel an honest cross-file edge table:

- relation in {calls, imports, inherits, mixes_in, ast_child, asg, …}
- confidence in {EXTRACTED, INFERRED, AMBIGUOUS}
- endpoints are (path, node_id) plus H_node for identity — never INFERRED as surgery address
- reply honesty: extracted_n, inferred_n, ambiguous_n (parallel to context_loss)

Do this by extending the existing CACHE-201 / PARSER-104 edges table and CachedAsgEdge — do not add query_graph, god_nodes, explain, shortest_path, or any other MCP tool. Do not add a new pack_context mode. Do not vendor Graphify or ECC.

## Reuse before write (Ponytail ladder)

YAGNI → in-tree → stdlib → already-installed dep → one line → minimum code.

In-tree reuse (pack these; do not rebuild):
- crates/symbotree-cache/src/lib.rs :: CachedAsgEdge, AstCache::asg_edges, replace_asg_edges
- crates/symbotree-stream/src/rank.rs :: StructuralGraph, include_call_edges, include_asg_edges
  (call edges are currently INTRA-file by identifier name — that is the gap)
- crates/symbotree-daemon/src/world.rs :: pack_context_travel, pack_context_quest, pack_context_evolve, enrich_locus_row
- crates/symbotree-daemon/src/platform.rs :: pack_context_dispatch
- crates/symbotree-daemon/src/mission_compiler.rs :: compile_prompt_ir, world_navigate_intent
  (do NOT change PromptIR in 4011; that is AGENT-3740)

Intra-file call edges already exist. WORLD-4011 is the SECOND PASS: resolve call/import names to (path, node_id) in OTHER files, stamp EXTRACTED when the import/call is explicit in the source AST, INFERRED when resolved only by name across files, AMBIGUOUS when multiple candidates remain.

## Fluency / pack rules

- Compile: cargo run -p symbotree-daemon --bin symbotree-mission-compiler -- compile --goal "…"
- Follow next_calls[] in order (follow-rate ≥ 0.95). After each MCP reply, recompile with --last-reply.
- Cloud Agents: python3 scripts/cursor_local_mcp.py --rpc tools/call --no-autostart. Do not autostart a second daemon.
- R1 pack_context comprehend. R3 edit needs hash AND node_id from query_ast_node.
- R4c: session_pack_reuse=hit + body_cited → reason from the prior STREAM with the same digest_id; do not re-request.
- R5: clamped=true → narrow; never same_payload_retry.
- Never reason from context_loss=true.
- Known path::name → query then edit-pack. Never land on known symbol.

## Do

1. Add confidence + relation to the persisted edge (migration must be fail-closed and tested; KERNEL-4201 one-parse-per-epoch still holds).
2. Second-pass resolver: for each file’s unresolved call/import identifiers, look up named decls in the AST cache (query_ast_node / ident index). 0 hits → drop or AMBIGUOUS stub that is NEVER a surgery target. 1 hit in another file → INFERRED (or EXTRACTED if an import AST node explicitly names that module). >1 hit → AMBIGUOUS, listed in honesty counts only.
3. STREAM / roam / quest / travel replies may cite compact op[calls]/op[imports] markers with confidence. Default emit EXTRACTED only; include INFERRED when the request already has world_id (landed). Never emit AMBIGUOUS as a traversable hop.
4. Tests: fixture with two Rust files (A calls B::foo; C has an ambiguous foo). Assert extracted/inferred/ambiguous counts, no surgery bind on INFERRED/AMBIGUOUS hashes, StructuralGraph gains the cross-file edge, mcp_tools_new=0, AUTONOMY_EDGE_TOOLS byte-stable, maturity pin untouched.
5. Evidence JSON next to WORLD-4011 notes. Update docs/project-files/README.md with the ticket row.

## Do not

- New MCP tool or new pack_context mode (quest/travel/evolve already exist).
- Widen public autonomy-edge. SYMBOTREE_ALLOW_TOOLS=all.
- Leiden communities, god-node ranking, PromptIR connect/trace, evolve edge_delta, compact hints, instinct JSONL, MinHash, SCIP, AgentShield, Graphify HTML/wiki, ecc.memory.md, 68-agent zoo (those are 4012+, AGENT-3740+, or refused).
- Use INFERRED/AMBIGUOUS edges as H_node identity or execute_ast_surgery targets.
- LSH / embeddings / HNSW / CausalGraph (CACHE-4405 / WORLD-4010 refuse).
- SGD on the Fluency compile path. Rewrite the maturity pin. L5 auto-merge main.
- Vendor /tmp/research-repos or add graphifyy / ecc-universal dependencies.
- Parallel-ticket spray. If you finish 4011 with tests+evidence and the user already asked for 4013, you may continue; otherwise stop after 4011.

## Done when

- Cross-file EXTRACTED/INFERRED/AMBIGUOUS edges persist in the AST cache and show up on a landed quest/travel/roam reply with honesty counts.
- Surgery still requires hash+node_id of an EXTRACTED/local node.
- Tests + evidence JSON + README row.
- Fluency catalog |P|<=32 unchanged. mcp_tools_new=0.

Ship order if unblocked later (do not start these in the 4011 PR unless asked):
WORLD-4011 → WORLD-4013 (symbol travel) → WORLD-4014 (evolve edge_delta) → WORLD-4012 (community tint) → AGENT-3740 (PromptIR) → AGENT-3741 (compact hint) → AGENT-3742 (playbook fingerprint). Park AGENT-3743 / CACHE-4406.
```

---

## Do / Do not (human index)

| Do | Do not |
|----|--------|
| Extend `CachedAsgEdge` / `edges` table | Add MCP `query_graph` |
| Second-pass name resolution across files | Replace continents with Leiden |
| Honesty counts on roam/quest/travel | Bind surgery to INFERRED hashes |
| 4011 tests + evidence | Import Graphify/ECC code |
| `mcp_tools_new=0` | New `pack_context` mode |

## Cost model (frozen)

\(J=T+50S+200E\). Cross-file edges that save a grep spray drop \(T\) and \(S\) without adding a tool (\(E\) stays 0 vs a new MCP).
