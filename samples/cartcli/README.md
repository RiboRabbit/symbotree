# CartCLI — register, login, add to cart

Simple terminal shop for Symbotree metrics demos.

## Assumptions

- “Card” = shopping cart
- Local JSON store (`store.json`); SHA-256 password hashes (**demo only**)
- Fixed in-process catalog (tea, mug, jam, tote)

## Commands

```text
register | login | logout | catalog | add | cart | help | quit
```

```bash
cd samples/cartcli
python3 cartcli.py          # interactive
make demo                   # scripted happy path
make test                   # unit tests
```

## Symbotree metrics (this session)

**MCP note:** `symbotree-private-plane` was unavailable (`serverStatus=error`).
Metrics come from the local CLI equivalent:

```bash
symbotree stream samples/cartcli/cartcli.py --benchmark --threshold-percentile 80
symbotree stream samples/cartcli/*.py --benchmark --threshold-percentile 40
```

| Surface | Source tokens | Stream tokens | Tokens saved | \(R\) | context_loss |
|---------|---------------|---------------|--------------|-------|--------------|
| `cartcli.py` @ thr=80 | 2069 | 86 | **1983** | **0.958** | false |
| both files @ thr=40 | 2722 | 403 | **2319** | **0.852** | false |

Simulated TTFT (`cartcli.py`): raw 25078 µs → stream 1282 µs → **~19.6×** speedup  
(`measurement_kind=simulated`; local LLM weights not loaded).

Full evidence: `evidence/CARTCLI-metrics-evidence.json`.
