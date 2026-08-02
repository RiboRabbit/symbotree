# SETUP-004: mock malloc eBPF probe + attach victim
#
# Targets:
#   all / mock-malloc  — clang -target bpf compile of mock_malloc.bpf.c
#   victim             — userspace PID for `bpftime attach`
#   verify             — help + compile + best-effort attach dry-run
#   clean

ROOT := $(abspath ../..)
OUTPUT := .output
CLANG ?= clang
CC ?= gcc
CFLAGS ?= -O2 -g -Wall
BPF_CFLAGS ?= -O2 -g -target bpf -D__TARGET_ARCH_x86 \
	-Iinclude -I/usr/include -Wno-unused-value -Wno-pointer-sign \
	-Wno-compare-distinct-pointer-types -fno-stack-protector

.PHONY: all mock-malloc verify clean help

all: mock-malloc victim

help:
	@echo "SETUP-004 samples/bpftime targets:"
	@echo "  make mock-malloc  - compile mock_malloc.bpf.o"
	@echo "  make victim       - build attach victim binary"
	@echo "  make verify       - run scripts/verify_bpftime_env.sh"
	@echo "  make clean"

$(OUTPUT):
	mkdir -p $(OUTPUT)

mock-malloc: $(OUTPUT)/mock_malloc.bpf.o

$(OUTPUT)/mock_malloc.bpf.o: mock_malloc.bpf.c include/bpf_helpers_min.h | $(OUTPUT)
	$(CLANG) $(BPF_CFLAGS) -c mock_malloc.bpf.c -o $@
	@test -s $@
	@echo "[samples/bpftime] compiled $@"

victim: victim.c
	$(CC) $(CFLAGS) victim.c -o $@
	@echo "[samples/bpftime] built $@"

verify:
	bash $(ROOT)/scripts/verify_bpftime_env.sh

clean:
	rm -rf $(OUTPUT) victim
