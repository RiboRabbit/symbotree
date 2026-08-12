# AGENT-3707 — Non-AST adapter lattice

## Assumptions (locked before coding)

1. **Patch dialect:** RFC6902-class JSON Patch ops (`add`/`remove`/`replace`/`move`/`copy`/`test`) on a JSON value tree. YAML uses the same ops after YAML-subset parse → Value (JSON-compatible configs + simple maps/seqs). No freeform whole-file dump field as Mut authority (`whole_file`/`dump`/`freeform` ⇒ `freeform_dump_refuse`).
2. **Markdown:** ATX heading hubs (`#`..`######`); locus = exact heading text; splice replaces body until next same-or-higher heading.
3. **Lockfile class (refuse=1.0):** `Cargo.lock`, `package-lock.json`, `poetry.lock`, `yarn.lock`, `pnpm-lock.yaml`/`yml`, `go.sum`, `Gemfile.lock`, `composer.lock` — basename \(O(1)\) classify; any mutate via `execute_ast_surgery` refuses with `lockfile_mutate_refuse`, `applied=0`.
4. **Verify matrix:** N=20 fixed fixtures (JSON/YAML/MD success + refuse + 6 lockfiles + budget + AST-path + malformed). Estimator \(\widehat{V}=S/N\) exact count; gate \(S/N\ge 0.90\) ∧ lockfile refuse rate \(=1.0\). Flakiness target \(=0\) (deterministic fixtures).
5. **\(c_m\) units:** \(\lceil |bytes|/4\rceil\) approx_cl100k proxy (min via saturating math). Admit iff \(\sum c(v)+c_m\le B\). Knapsack Evict_B density eviction \(O(n^2\log n)\) worst-case mirrors daemon horizon eviction.
6. **Surface:** no new MCP tool (`mcp_tools_new=0`); early branch on existing `execute_ast_surgery` when `media_patch` present or `replacement_kind=media_adapter_v1`. Playbook `non_ast_adapt` Full with \(\hat J=340\).
7. **Languages/media in suite:** JSON, YAML, Markdown only. AST source paths refuse media rail (`media_on_ast_path`).

## Design answers

### [Systems Architect] Adapter interfaces beside AST Mut
| Media | Inputs | Locus | Verify | Honesty |
|-------|--------|-------|--------|---------|
| JSON | `MediaPatch{ops}` RFC6902 | JSON Pointer | `schema_required` keys post-apply | `ok/applied/persisted/dry_run/verified/c_m/refuse_code` |
| YAML | same ops on Value tree | JSON Pointer on parsed YAML | same | same |
| Markdown | `heading` + `section_body` | ATX heading hub text | heading still present post-splice | same |

Sits as an early rail inside `execute_ast_surgery` (same MCP tool as greenfield / `ast_splice_v1`) — no dual Mut tool chaos, no new `pack_context` mode, no MCP `mission`.

### [Algorithmic Master] Complexity + \(c_m\)
- Path classify / lockfile refuse: \(O(1)\) basename.
- JSON patch apply: \(O(|ops|\cdot d)\) pointer depth \(d\); space \(O(n)\) document.
- YAML subset parse/emit: \(O(n)\).
- MD heading splice: \(O(n)\) lines.
- Knapsack Evict_B with media: \(O(n^2\log n)\) victim loops; postcondition \(\sum c\le B\).
- \(c_m=\lceil |bytes|/4\rceil\) folded as a budget item so \(\sum_v c(v)+c_m\le B\) is falsifiable in CI.

### [Applied Mathematician] Verify ≥ 0.90
Definition: fixture row is verified iff `(ok==expect_ok) ∧ (refuse_code match) ∧ applied=0` under dry_run.  
\(\widehat{V}=S/N\) with \(N=20\) fixed. Gate: \(\widehat{V}\ge 0.90\) (i.e. \(S\ge 18\)) and lockfile refuse rate \(=1.0\). Assumptions: IID under fixed fixtures; no wall-clock flake.

### [Cognitive Neuroscientist / AI/ML] Attention / budget
\(c_m\) is a scarce-resource tax on working-set capacity (Evict_B), analogous to working-memory load — not “smarter parsing.” No online SGD / plasticity for adapter ranking (`LOAD=0` fail-closed unchanged).

### [Out-of-the-Box] Rail preference
| Prefer AST (3704/3706) | Prefer NonAst (3707) |
|------------------------|----------------------|
| `.rs/.py/.c/…` Mut | `.json/.yaml/.md` structured edit |
| K_core kind exists | heading-hub MD section |
| | never lockfiles |

Encoded in playbook `refuse_if` + `media_on_ast_path` / lockfile refuse / mission `next_calls` note.

### [QA trio]
- Unit: invalid patch, schema miss, bad heading, lockfile path, freeform dump, budget exceed, path escape.
- Integration: dry_run `applied=0`; lockfile refuse matrix; mission Full.
- Suite: Verify≥0.90 (N=20).
- Stress: lockfile attempts refuse 1.0; oversized media vs \(B\).
- Flakiness target \(=0\).

## Live post-redeploy

Private-plane tip advanced with AGENT-3707 schema (`media_patch` / `budget_tokens` / `working_set_cost` on `execute_ast_surgery`).

| Gate | Result |
|------|--------|
| JSON dry_run Admit | `ok=true`, `applied=0`, `verified=true`, `rail=media_adapter_v1`, `c_m=19` |
| Lockfile refuse | `Cargo.lock` → `refuse_code=lockfile_mutate_refuse`, `applied=0` |
| mcp_tools_new | 0 |

## Measured

| Metric | Target | Measured |
|--------|--------|----------|
| Adapter Verify | ≥0.90 | 1.0 (20/20) |
| Lockfile refuse | 1.0 | 1.0 (6/6 class + suite) |
| ∑c+c_m≤B | holds | knapsack tests |
| applied on Deny/dry_run | 0 | 0 |
| Path escape | refuse | `path_escape` |
| Invalid patch / schema miss | structured | not `-32000` |
| mcp_tools_new | 0 | 0 |
| Maturity pin | unchanged | `5e29a6ec…` / sha256 pin |
| `non_ast_adapt` | Full | Full |
| `mutate_via_template` | stub residual | stub |

## Stress-test / limits
- Analogy break: biological working-memory ≠ LLM context; we only borrow the **bounded capacity tax** (\(c_m\)).
- Scales badly if agents JSON-patch megabyte lock-shaped JSON that is not classified as lockfile — still charged \(c_m\) and Evict_B, but prefer package-manager regenerate for lockfiles.
- Simpler approach that can outperform: for a one-key JSON bump, a tiny specialized setter beats full RFC6902 — we keep RFC6902 for one lattice.

## Residual roadmap
- **AGENT-3708** Scheduled E∞ coverage (soak-then-act) — next consumer; not implemented here.
- **AGENT-3709** Verify bundle fail-closed on durable apply — separate ticket; adapter Verify here is schema/heading only.
- Leave `mutate_via_template` stub unless Mut wiring proven non-regressive on Job A \(\Gamma\).
- Do not start 3710+ in this ticket.
