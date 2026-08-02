/* SETUP-004 mock malloc uprobe — compiles with clang -target bpf.
 *
 * Uses the local bpf_helpers_min.h surface so the probe does not depend on
 * architecture-specific kernel UAPI paths (asm/types.h) that are often missing
 * when compiling -target bpf outside a full kernel/libbpf example tree.
 */
#define BPF_NO_GLOBAL_DATA 1

#include "bpf_helpers_min.h"

#ifndef BPF_MAP_TYPE_HASH
#define BPF_MAP_TYPE_HASH 1
#endif

struct {
	__uint(type, BPF_MAP_TYPE_HASH);
	__uint(max_entries, 1024);
	__type(key, __u32);
	__type(value, __u64);
} libc_malloc_calls_total SEC(".maps");

static __always_inline int increment_map(void *map, void *key, __u64 increment)
{
	__u64 zero = 0;
	__u64 *count = bpf_map_lookup_elem(map, key);

	if (!count) {
		bpf_map_update_elem(map, key, &zero, BPF_NOEXIST);
		count = bpf_map_lookup_elem(map, key);
		if (!count)
			return 0;
	}
	__u64 res = *count + increment;
	bpf_map_update_elem(map, key, &res, BPF_EXIST);
	return 0;
}

SEC("uprobe/libc.so.6:malloc")
int do_count(struct pt_regs *ctx)
{
	__u32 pid = bpf_get_current_pid_tgid() >> 32;

	(void)ctx;
	bpf_printk("symbotree mock malloc from pid %u\n", pid);
	increment_map(&libc_malloc_calls_total, &pid, 1);
	return 0;
}

char LICENSE[] SEC("license") = "Dual BSD/GPL";
