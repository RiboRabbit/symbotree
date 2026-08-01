# third_party

Place vendored dependencies here.

## bpftime (SETUP-004 / INSTRUMENT-601)

```bash
SYMBOTREE_BOOTSTRAP_BPFTIME=1 bash scripts/bootstrap.sh
```

This clones `eunomia-bpf/bpftime` and attempts `make build`.

INSTRUMENT-601 embeds a userspace probe engine in `symbotreed` that uses the
bpftime CLI when present (`~/.bpftime` or `SYMBOTREE_BPFTIME`). When the CLI
is absent, the engine still attaches selective high-risk AST probes rootlessly
via the in-process userspace backend (`SYMBOTREE_FORCE_USERSPACE_ENGINE=1`).
