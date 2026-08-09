# LIVE-0007 — bpftime allowlisted debug-binary attach fixture

**Status:** `unit_proven` (tip lag vs private plane)  
**Ship PR:** https://github.com/RiboRabbit/symbotree/pull/246  
**Evidence:** `docs/project-files/14-world/LIVE-0007-bpftime-allowlisted-binary-evidence.json`

## Assumptions

- Session write allowlist: `.symbotree/**`, `artifacts/**`; `samples/**` deny-for-write
- Plane tip at Phase 0/3: `41155c48…` (LIVE-0008 merge); workspace/main: `f57f6e8…` (postdeploy #245)
- Branch tip includes LIVE-0007 fixture; plane checkout does **not** until merge+redeploy
- Maturity pin frozen: sha256 `5e29a6ec…` / content_hash `57319b31…`
- Unlock `human_unlock_3523_multi_host_soak` absent ⇒ `e4_fs_stitch=absent_single_host_poc`

## Tip lag call

| Ref | SHA |
|-----|-----|
| `origin/main` | `f57f6e8…` |
| Plane `world_commit.tip_git_sha` | `41155c48…` |
| Branch (this PR) | see evidence JSON |

**Lag kind:** plane behind workspace/main **and** behind this PR.  
**Honesty:** stamp `unit_proven` only — **not** `live_proven_post_redeploy` until plane tip includes the allowlisted ELF and live attach returns `ok=true`.

## Phase 0 choice

**Chose:** stage tiny ELF under `.symbotree/fixtures/` (session allowlist; plane-checkout readable after tip catch-up).

| Option | Finding | Cost |
|--------|---------|------|
| Allowlisted ELF under `.symbotree/fixtures/` | No prior ELF; `/usr/bin/true` only partial smoke | \(O(\|bytes\|)\) commit + rebuild note |
| `artifacts/**` only | gitignored — not on plane tip | Unreachable for live after merge |
| Honest unblockable residual | Not needed — gcc available; ELF ~18 KiB | — |

`/usr/bin/true` alone does **not** close LIVE-0007 (documented partial only).

## What shipped

1. **Binary:** `.symbotree/fixtures/bpftime_attach_victim` (ELF64 x86-64, `gcc -O0 -g`)
2. **Source:** `.symbotree/fixtures/bpftime_attach_victim.c`
3. **Attach source:** `.symbotree/fixtures/raw_sql.c`
4. **Recovery:** LIVE-0011 `probe_binary_not_found` → recovery points at allowlisted ELF
5. Schema descriptions + unit / daemon_rpc / allowlist tests

Complexity: attach \(O(|targets|)\); fixture staging \(O(|bytes|)\); refuse \(O(1)\).

## Unit / local CI

| Gate | Result |
|------|--------|
| `cargo fmt --check` | pass |
| `LOAD=0 cargo clippy --workspace --all-targets -- -D warnings` | pass |
| `LOAD=0 cargo test --workspace` | pass |
| Allowlisted attach unit | `ok=true`, ELF magic, `attachment_count≥1` |
| Missing-binary refuse | `probe_binary_not_found` + recovery → fixture |
| LIVE-0008 non-regress | unit + daemon_rpc green |

## Live (plane tip lag)

| Call | Result |
|------|--------|
| Allowlisted ELF attach | `probe_binary_not_found` — fixture absent on plane tip (expected) |
| Missing binary | `probe_binary_not_found` (shape held; recovery still old tip text) |
| `/usr/bin/true` + `raw_sql.c` | `ok=true` attachment_count=7 — **partial only** |
| LIVE-0008 inject/attach fixture | `ok=true` |
| LIVE-0008 miss | `usdt_source_not_found` |
| LIVE-0005 blank name | `query_name_blank` |
| LIVE-0010 rust codegen | `language_unsupported_codegen` |
| LIVE-0011 surgery miss | `surgery_target_not_found` |
| LIVE-0012 path-only `platform.rs` | `selector_absent=true`, `named_decl_density=1.0` |
| C surgery dry_run | `planned=1`, `applied=0` |
| land plasticity | `mcp_tools_new=0`, `promote_ready=false`, `e4_fs_stitch=absent_single_host_poc` |

## Residual after this PR

- **Live prove post-redeploy** when plane tip ≥ this merge (then stamp `live_proven_post_redeploy`)
- Multi-host unlock still absent
- LIVE-0008 already done (non-regress only here)

## Explicit non-claims

No multi-host / L5 / edge widen / maturity mutate / new tool/mode / `samples/**` write enablement.  
`/usr/bin/true` alone ≠ LIVE-0007 done.  
No false `attach_ok` claimed while plane lacks the allowlisted ELF.
