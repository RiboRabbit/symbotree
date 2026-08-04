# CIOPS-2800 | Local CI act non-interactive defaults

**Type:** Epic  
**Status:** Complete (CIOPS-2801 implemented)  
**Depends on:** CIOPS-2700 (complete — do not reopen)  
**Owner role:** Principal Architect  

---

## 1. Problem / why now

Live cinf smoke (`run_local_ci` on `RiboRabbit/symbotree@main`) failed in
seconds with `act` **first-run TTY survey** (Large / Medium / Micro) then
`fatal: EOF`. Measured: run `lci-1785871058753`, exit 1, log shows interactive
prompt under no-TTY daemon spawn. Local CI MCP is unusable until act is
non-interactive.

## 2. Scope sentinel

This epic **will NOT**:

- Reopen CIOPS-2700 or change capacity / MCP tool schemas.
- Widen `autonomy-edge` or add a new MCP server.
- Change remote GitHub Actions tools.
- Pin a specific GH Actions job matrix beyond default platform `-P` maps.

## 3. Tickets

| ID | Concern | Depends on |
|----|---------|------------|
| **CIOPS-2801** | ActRunner `-P` + stdin null + cinf `actrc` seed | CIOPS-2706 |

## 4. Definition of Done

1. `ActRunner` always passes `-P label=image` (and `stdin(null)`); unit pin.
2. cinf `n1.yml` mirror seeds `~/.config/act/actrc` after act install.
3. Live `run_local_ci` no longer fails with the image survey / `EOF`.
4. Catalog phase 17 `next_open()` is `None` when CIOPS-2801 is implemented.
