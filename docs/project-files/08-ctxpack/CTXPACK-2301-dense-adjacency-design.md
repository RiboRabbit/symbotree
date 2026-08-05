# CTXPACK-2301 | Dense adjacency / score storage design + spike measurements

**Type:** Ticket (epic CTXPACK-2300)
**Status:** Pending
**Severity of the defect it closes:** Pack-path HashMap churn on every ranked pack after I/O fuse — design must land before any STREAM-302 rewrite
**Depends on:** CTXPACK-2203 (graph-fuse freeze closed), STREAM-302 `pagerank` / `StructuralGraph`

---

## 1. The problem, measured

`pagerank` today rebuilds HashMap-backed score / out-degree / inbound structures
on every call, then allocates a fresh `next` HashMap each power iteration.
`StructuralGraph.adjacency` is already `HashMap<u64, Vec<u64>>` keyed by sparse
Tree-sitter node ids.

After CTXPACK-2201/2202, ranked packs materialize AST/ASG once. The remaining
named cost on this path is map churn — but densifying without a freeze contract
risks FP-order drift at the percentile cutoff.

This ticket **does not rewrite PageRank**. It designs the dense layout and
measures the before-state so 2302 has a reviewed contract.

---

## 2. The fix (design + spike only)

1. Document a dense adjacency / score layout, e.g.:
   - stable `nodes: Vec<u64>` order → dense index `0..n`
   - CSR or `offsets` + `edges` arrays for outbound (and inbound for pull)
   - `scores` / `next` as `Vec<f64>` of length `n`
2. Spike measurements on ranked pack / STREAM-304 fixtures: HashMap construct
   counts, per-iteration allocs, node/edge cardinalities (acceptance currency —
   not wall-clock vibes).
3. Draft freeze contract: bit-identical scores **or** ratified ε with
   **identical retained sets**, plus CTXPACK-2002 ratchet / STREAM-304 hold.
4. Explicitly keep cutoff / damping / floor / anchors unchanged in this ticket.
5. Soft→partial LangGraph `pack_path_dense_pagerank` flags for design presence.

---

## 3. Acceptance

- [ ] Dense layout design written (this ticket / epic cross-links)
- [ ] Before-state counters recorded (alloc / call-count / asymptotic)
- [ ] Freeze equality contract drafted (bit-identical vs ratified)
- [ ] `pagerank` still HashMap-backed; no STREAM-302 behavior change
- [ ] Catalog: CTXPACK-2301 `implemented`; `next_open(21)` → CTXPACK-2302
- [ ] No MCP / allowlist / CTXPACK-2400 work

## 4. Out of scope

Dense implementation (CTXPACK-2302), freeze closeout (CTXPACK-2303), surgery
(CTXPACK-2400), MCP surface changes.
