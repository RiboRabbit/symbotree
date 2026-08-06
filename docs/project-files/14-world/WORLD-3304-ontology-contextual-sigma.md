# WORLD-3304 | Ontology + Contextual Goodness σ

**Type:** Implementation ticket  
**Status:** Pending  
**Epic:** WORLD-3300  
**Priority:** 138  
**Depends on:** WORLD-3303  

---

## 1. Intent

Give the world **out-of-the-box intuition**: every locus carries kind κ,
properties Φ, affordances α, and contextual score

\[
\sigma(v\mid C)=\tanh(\mathbf{w}(C)^\top\mathbf{s}(v))\in(-1,1).
\]

## 2. Behavior

- Deterministic classifiers from Tree-sitter kind, path/crate priors, ASG role,
  SAST/mask signals (reuse existing detectors where present).
- Quest contexts: `explore`, `security`, `heal`, `latency` with fixed initial
  \(\mathbf{w}(C)\) (calibration learning → E1 follow-on).
- LAND tints continents by mean σ; TRAVEL/ROAM may bias teleport by \(e^{\beta\sigma}\).
- Honesty: expose `score`, `score_axes`, `context`, `confidence`.

## 3. DoD

- [ ] Every land/roam/travel locus row includes κ + σ(C) for active context
- [ ] Affordances gate illegal verbs in reply hints (e.g. no raw pack on secret)
- [ ] Unit tests for σ under explore vs security (sign flip possible)
- [ ] No LLM required for baseline κ/σ
- [ ] Catalog → WORLD-3305

## 4. Out of scope

Online w calibration from heal outcomes (E1); clinic mutators (3306).
