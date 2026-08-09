# WORLD-3600 — Agent prompt pack (Phase 46)

Ready-to-copy prompt after catalog opens WORLD-3600 / Phase 46.

```text
You are implementing WORLD-3600 World↔Repo Multi-Agent Field.

Strictly use symbotree MCP (pack_context R1–R7).
Read first:
- docs/project-files/14-world/WORLD-3600-world-repo-multi-agent-epic.md
- docs/project-files/14-world/WORLD-3300-ultimate-epochs.md
- docs/project-files/15-cognitive/COGARCH-3525-agent-tool-use-standard-adr.md

Hard non-goals:
- No new MCP tool / no new pack_context mode by default
- No autonomy-edge widen / no SYMBOTREE_ALLOW_TOOLS=all on public
- No L5 auto-merge to main
- No silent maturity overwrite (pin H'=57319b31… / sha256 5e29a6ec…)
- No fake multi-host proof without unlock (COGARCH-3523 / WORLD-3607)

Start with WORLD-3601 ADR + gap matrix only unless ticket says otherwise.
World = B-bounded evolving working set + Merkle H(S) bound to git_sha — not full-repo omniscience.
Follow COGARCH-3525 tool-use playbooks for agent paths.
Restore maturity pin byte-identity if tests mutate it.
```
