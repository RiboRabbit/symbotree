# SETUP-004 convenience targets for the bpftime userspace eBPF toolchain.
#
# Source lives in third_party/bpftime (git submodule or bootstrap clone).
# Install prefix defaults to ~/.bpftime (on PATH in the Dev Container).

ROOT := $(abspath ..)
BPFTIME_SRC := $(ROOT)/third_party/bpftime
JOBS ?= $(shell nproc 2>/dev/null || echo 2)

.PHONY: help fetch build install mock-malloc verify clean-agent

help:
	@echo "SETUP-004 third_party targets:"
	@echo "  make fetch        - clone/init bpftime into third_party/bpftime"
	@echo "  make build        - make release (CLI + libbpftime-agent.so → ~/.bpftime)"
	@echo "  make install      - alias for build"
	@echo "  make mock-malloc  - compile samples/bpftime mock probe"
	@echo "  make verify       - bpftime --help + mock compile + attach dry-run"
	@echo "  make clean-agent  - remove ~/.bpftime Symbotree marker (keeps sources)"

fetch:
	bash $(ROOT)/scripts/bootstrap_bpftime.sh

build install:
	SYMBOTREE_BPFTIME_FORCE_REBUILD=1 bash $(ROOT)/scripts/bootstrap_bpftime.sh

mock-malloc:
	$(MAKE) -C $(ROOT)/samples/bpftime mock-malloc victim

verify:
	bash $(ROOT)/scripts/verify_bpftime_env.sh

clean-agent:
	rm -f $(HOME)/.bpftime/.symbotree-bpftime-ready
