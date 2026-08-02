# SETUP-004 mock malloc eBPF probe

Minimal userspace-attach fixture used to validate the bpftime Dev Container
toolchain without requiring the full nested `eunomia-bpf/bpftime` example tree.

## Build

```bash
make -C samples/bpftime all
# → samples/bpftime/.output/mock_malloc.bpf.o
# → samples/bpftime/victim
```

## Verify (PATH + help + attach dry-run)

```bash
# After Dev Container postCreate (or manual bootstrap):
SYMBOTREE_BOOTSTRAP_BPFTIME=1 bash scripts/bootstrap_bpftime.sh
make -C samples/bpftime verify
# or:
bash scripts/verify_bpftime_env.sh
```

## Attach without sudo

```bash
./samples/bpftime/victim &
pid=$!
bpftime --dry-run attach "$pid"   # or live: bpftime attach "$pid"
kill "$pid"
```

Live `bpftime attach` may fail when the host lacks ptrace/capabilities; the
bootstrap and verify scripts treat that as an accepted dry-run / best-effort
outcome (SETUP-004 DoD).
