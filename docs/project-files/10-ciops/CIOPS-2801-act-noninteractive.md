# CIOPS-2801 | ActRunner non-interactive platform defaults

**Type:** Implementation  
**Status:** Implemented  
**Epic:** CIOPS-2800  
**Depends on:** CIOPS-2706  

---

## 1. Problem (measured)

`run_local_ci` on live cinf (`lci-1785871058753`) failed: act prompted for
default image then `fatal: EOF` (no TTY).

## 2. Fix

- `ActRunner::platform_args()` → `-P ubuntu-{latest,24.04,22.04,20.04}=image`
  (`SYMBOTREE_ACT_IMAGE` or `catthehacker/ubuntu:act-latest`).
- Spawn with `stdin(Stdio::null())`.
- cinf `n1.yml` `s6b`: write `~/.config/act/actrc` with the same `-P` lines.
- LangGraph `local_ci_validate` chunk for CIOPS-2801.

## 3. Acceptance

- [x] Unit test: platform args are paired `-P` / `label=image`
- [x] Act spawn uses null stdin + platform args
- [x] Mirror `n1.yml` seeds actrc
- [ ] Live re-run after deploy does not show image survey (operator)

## 4. Out of scope

Capacity math, MCP schema changes, remote Actions tools.

## 5. Depends on

CIOPS-2706 (epic CIOPS-2700 closed).
