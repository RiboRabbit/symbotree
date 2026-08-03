# CTXPACK-2002 | Real-repository measurement baseline + ratchet

**Type:** Ticket (epic CTXPACK-2000)
**Status:** Implemented
**Depends on:** CTXPACK-1801 (`pack_context` + dispatch-point clamp), CTXPACK-1802
(session accounting harness, STREAM-304 tokenizer reuse), CTXPACK-1903/1905
(bounded replies), CTXPACK-1904 (threshold escalation), CTXPACK-2001
(sequencing: both edit accounting-adjacent surfaces)

Every number CTXPACK-1800..1900 published is measured on `samples/benchmark/` —
ten synthetic STREAM-304 fixtures built from repeated near-identical blocks
(`orphan_helper_N` / `core_util_N` / `risk_check_N` / `order_execute_N`) — and
nothing in the repository said so.

The surprise on measuring the repository's *own* code is the direction: real
first-party sources compress **better** than the synthetic suite (0.9644
aggregate vs 0.8933), because the fixtures are already dense with control flow —
every block is an `if`/`for`/`return`, so the percentile cutoff has little
boilerplate to drop — while real files carry imports, derives, error enums and
test modules that strip cleanly. So the honest problem was never an inflated
headline. It was an **unstated scope**, plus the absence of any guard against
regression on real code.

> **Scope sentinel.** This ticket adds a second measurement artifact *beside* the
> frozen one. `samples/benchmark` stays at exactly 10 fixtures,
> `session-tasks.json` at 12 turns, and `CTXPACK-1802-session-report.json`
> remains **the** STREAM-304 artifact. No tokenizer rework, no second token
> model, no new hard threshold for real code, and `TOKEN_REDUCTION_TARGET` is not
> weakened. No third-party code is vendored.

---

## 1. The corpus is a rule, not a list

A hand-picked file list is a corpus that can be cherry-picked later, so
membership is a **rule**, recorded in the artifact as `corpus_rule`:

> every **git-tracked** file under `crates/` or `python/symbotree_orchestrator/`
> whose language `Language::from_path` recognises and whose size is at least
> `MIN_SOURCE_BYTES` (512).

That deliberately includes `crates/*/tests/` and the orchestrator's test suite:
tests are first-party source, and excluding them would be exactly the kind of
choice the rule exists to prevent. `samples/` is absent because that is where the
frozen synthetic corpus lives, and `third_party/` because vendoring is out of
scope.

Exclusions are allowed, but each one is enumerated **in the artifact** with a
reason and a size, so an exclusion is reviewable rather than invisible. Measured:

| Excluded | Count | Reason |
|---|---:|---|
| `.toml`, `.md` under the roots | 14 | `Language::from_path` does not recognise the extension, so `pack_context` cannot pack it |
| `__init__.py` (97 B), `__main__.py` (81 B) | 2 | below `MIN_SOURCE_BYTES`: a reply that small measures its own envelope, not the compression |

`MIN_SOURCE_BYTES = 512` was chosen to exclude exactly those two module shims
and nothing else in this tree; both are named in the artifact with their sizes.

---

## 2. Measured (reproducible offline)

```bash
# The committed baseline: 264 files, ~45 s in a release build, offline
cargo run --release -p symbotree-daemon --bin symbotree-real-repo-baseline -- --write

# Ratchet only
cargo run --release -p symbotree-daemon --bin symbotree-real-repo-baseline -- --check

# Fast developer loop (12 files per language)
cargo run -p symbotree-daemon --bin symbotree-real-repo-baseline -- \
    --max-files-per-language 12 --summary
```

Committed artifact: `CTXPACK-2002-real-repo-report.json`. It reuses STREAM-304's
`approx_cl100k` tokenizer and drives the real `platform::dispatch_tool`
`pack_context` path, so the dispatch-point budget clamp is inside the
measurement exactly as a client would receive it.

### Overall (264 files, 700,253 source tokens → 24,897 stream tokens)

| | Value |
|---|---:|
| Aggregate reduction | **0.9644** |
| min / p25 / median / p75 / max | 0.8948 / 0.9608 / 0.9690 / 0.9747 / 0.9994 |
| Files below `TOKEN_REDUCTION_TARGET` (0.75) | **0** |
| `context_loss` | **0** |
| CTXPACK-1904 escalations | **4** (all to cutoff 60) |
| Clamped replies | **0** |

### Per language

| Language | Files | Aggregate | min | p25 | median | p75 | max | Escalated | Clamped |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `rust` | 140 | 0.9611 | 0.9015 | 0.9561 | 0.9638 | 0.9713 | 0.9973 | 1 | 0 |
| `python` | 124 | 0.9730 | 0.8948 | 0.9683 | 0.9712 | 0.9752 | 0.9994 | 3 | 0 |

Named worst files (the ratchet's most useful rows, because an aggregate cannot
tell you *which* file got worse):

| File | Reduction |
|---|---:|
| `python/symbotree_orchestrator/tests/test_catalog.py` | 0.8948 |
| `crates/symbotree-cache/tests/secret_masking.rs` | 0.9015 |
| `python/symbotree_orchestrator/tests/test_mvcc_stress.py` | 0.9225 |
| `crates/symbotree-instrument/src/session.rs` | 0.9349 |
| `crates/symbotree-stream/src/encode.rs` | 0.9370 |

### The headline is the escalation and clamp counts

These are the **first measurement of CTXPACK-1903/1904/1905 on non-synthetic
code**, and they are the reason to read this artifact rather than the aggregate:

- **CTXPACK-1904 escalation fires, and works.** Four real files reported
  `context_loss` at the default cutoff and recovered at 60:
  `crates/symbotree-stream/src/filter.rs` (78 pre-threshold symbols, 0.9683),
  `python/.../tests/test_mvcc_stress.py` (69, 0.9225),
  `python/.../tests/test_rpc_daemon.py` (50, 0.9428), and
  `python/.../tests/test_otel_profiling.py` (33, 0.9456). None needed the second
  rung (40), and every escalated file still lands far above the per-file target.
  Before this artifact, that fix had only ever been measured on snippet fixtures.
- **CTXPACK-1903/1905 clamps never fire.** Zero clamped replies over 264 real
  files at the default 8,000-token budget, including the largest first-party
  sources. That is the property those tickets were fixing for: a `pack_context`
  reply scales with the *stream*, not the file.

### No real file lands below the target

`sub_target_files` is empty: the worst real file in this repository is 0.8948,
which is 0.145 above `TOKEN_REDUCTION_TARGET`. The report still carries the
machinery to name and characterise such a file (`cause_class` of
`data-literal-heavy` / `generated` / `very-small` / `unclassified`) so that when
one appears it is a recorded decision rather than an anomaly averaged away.

---

## 3. Ratchet, not target

The recorded distribution **is** the baseline.
`fresh_run_does_not_regress_against_the_committed_baseline` fails when a fresh
run falls below the committed one by more than `RATCHET_TOLERANCE = 0.01` on the
overall aggregate / min / median or on any per-language aggregate or min, and
fails at **any** magnitude on a new clamped reply, a new `context_loss`, a new
sub-target file, or a language that disappeared.

Deliberately absent: a new threshold for real code. Real code is allowed to
compress however it compresses; only a regression against what was already
measured is a failure, and `TOKEN_REDUCTION_TARGET` keeps meaning exactly what
STREAM-304 made it mean.

The tolerance is one percentage point. The measurement is deterministic — same
tokenizer, same cutoff, same files — so the only genuine source of movement is a
ranking or serialization change; the tolerance exists to absorb the churn of
editing the corpus itself, since this baseline measures the repository's own
sources and every commit under `crates/` changes the input.

`ratchet_fails_on_a_regression_and_passes_on_an_improvement` proves the ratchet
is a ratchet: a five-point drop trips it, a single new clamped reply trips it, an
improvement passes, and jitter inside the tolerance passes.

### Runtime, bounded and documented

| Path | Files | Time |
|---|---:|---:|
| Release binary, full corpus | 264 | ~45 s |
| Debug test profile, full corpus (default in `cargo test --workspace` and CI) | 264 | ~135 s |
| `SYMBOTREE_REAL_REPO_MAX_FILES_PER_LANGUAGE=6` | 12 | ~13 s |

Setting `SYMBOTREE_REAL_REPO_MAX_FILES_PER_LANGUAGE` opts a developer loop out.
It runs the measurement and reports that the *comparison* was skipped, rather
than comparing a sample against a full-corpus baseline — a sampled `min` can only
improve, so such a comparison would produce a false pass.

---

## 4. What each corpus does and does not evidence

Stated in one sentence each in the CTXPACK-1802 measured-results section, the
CTXPACK-1800 measured paragraph, and the CTXPACK-1900 epic doc, and recorded in
the artifact's own `evidence_scope` field so the scope travels with the numbers:

1. `samples/benchmark` (10 synthetic STREAM-304 fixtures) is a **lower** bound
   for this repository's own code — never an upper bound; the measurement
   contradicts that.
2. This artifact measures real first-party code, which reduced *more* than the
   synthetic suite.
3. Neither corpus is evidence about a **third-party** repository, and none is
   vendored to pretend otherwise.

---

## 5. Invariants preserved

1. `samples/benchmark` untouched at 10 fixtures; `session-tasks.json` at 12
   turns; `CTXPACK-1802-session-report.json` byte-identical and still reproduced
   by `scripts/validate_session_accounting.sh`
   (`session_reduction_ratio=0.4931`).
2. `pack_context` remains the one CTXPACK MCP tool; no schema change, no new
   reply field, no change to the four reply bounds or
   `PACK_THRESHOLD_FALLBACKS`.
3. STREAM-301..304 internals, the `approx_cl100k` tokenizer, and CACHE hashing
   are unchanged — this ticket only *consumes* them.
4. Public Cloud Run `autonomy-edge` tool list byte-for-byte unchanged;
   `pack_context` absent from the edge; never `SYMBOTREE_ALLOW_TOOLS=all`; no
   plaintext tokens.
5. Z3 / BMC / decoder gates and heal / promote / release surfaces untouched.

---

## 6. Verification

```bash
cargo test -p symbotree-daemon --lib real_repo_baseline
cargo run --release -p symbotree-daemon --bin symbotree-real-repo-baseline -- --check
bash scripts/validate_session_accounting.sh        # the frozen artifact still reproduces
python -m pytest python/symbotree_orchestrator/tests/test_session_accounting.py
```

The LangGraph `session_accounting_validate` node gains a `real_repo_baseline`
chunk: the artifact exists, covers more than one language, records the
distribution plus the escalation and clamp counts, carries the ratchet assertion
and tolerance, leaves the synthetic suite at 10 fixtures / 12 turns, and the
scope sentences are present in all three docs. No live daemon required.

---

## 7. References

- Harness: `crates/symbotree-daemon/src/real_repo_baseline.rs`
- Binary: `crates/symbotree-daemon/src/bin/real_repo_baseline.rs`
- Artifact: `docs/project-files/08-ctxpack/CTXPACK-2002-real-repo-report.json`
- Frozen counterpart: `CTXPACK-1802-session-report.json`,
  `CTXPACK-1802-cursor-default-on-session-accounting.md` §5
- Epic: `CTXPACK-2000-multi-client-readiness-honest-baselines.md`
