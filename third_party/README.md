# third_party

Place vendored dependencies here.

## bpftime (SETUP-004 / INSTRUMENT-601)

Userspace eBPF runtime ([eunomia-bpf/bpftime](https://github.com/eunomia-bpf/bpftime)).
Registered as a git submodule at `third_party/bpftime` (also shallow-cloned by
bootstrap when the submodule is not initialized). Upstream does not publish
installable release binaries, so Symbotree builds from source into `~/.bpftime`.

### Dev Container (automatic)

`.devcontainer/devcontainer.json` runs:

```bash
SYMBOTREE_BOOTSTRAP_BPFTIME=1 bash scripts/bootstrap.sh
```

on `postCreateCommand`. That fetches bpftime, runs `make release` (CLI +
`libbpftime-agent.so` → `~/.bpftime`), compiles `samples/bpftime` mock malloc,
and wires `~/.bpftime` onto `PATH`.

### Manual

```bash
# Full SETUP-004 bootstrap (fetch + build + mock probe + attach dry-run)
SYMBOTREE_BOOTSTRAP_BPFTIME=1 bash scripts/bootstrap.sh
# or directly:
bash scripts/bootstrap_bpftime.sh

# Convenience make targets
make -C third_party help
make -C third_party mock-malloc
make -C third_party verify
```

### PATH

The Dev Container image and compose file prepend `/home/vscode/.bpftime` to
`PATH`. Bootstrap also appends a snippet to `~/.bashrc` so interactive terminals
resolve `bpftime load` / `bpftime attach` without sudo.

### INSTRUMENT-601 note

`symbotreed` uses the bpftime CLI when present (`~/.bpftime` or
`SYMBOTREE_BPFTIME`). When the CLI is absent, the in-process userspace backend
still attaches selective high-risk AST probes rootlessly
(`SYMBOTREE_FORCE_USERSPACE_ENGINE=1`).
