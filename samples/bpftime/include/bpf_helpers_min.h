/* Minimal BPF helper surface for SETUP-004 mock malloc probe compilation.
 * Prefer system <bpf/bpf_helpers.h> when libbpf-dev is installed; this header
 * is a fallback so `make mock-malloc` works in constrained toolchains.
 */
#ifndef SYMBOTREE_BPF_HELPERS_MIN_H
#define SYMBOTREE_BPF_HELPERS_MIN_H

typedef unsigned char __u8;
typedef unsigned short __u16;
typedef unsigned int __u32;
typedef unsigned long long __u64;
typedef __u16 __be16;
typedef __u32 __be32;
typedef __u64 __be64;

#define __uint(name, val) int(*name)[val]
#define __type(name, val) typeof(val) *name
#define __array(name, val) typeof(val) *name[]

#define SEC(name) __attribute__((section(name), used))

#ifndef __always_inline
#define __always_inline inline __attribute__((always_inline))
#endif

#ifndef __BPF_MAP_TYPE
enum bpf_map_type {
  BPF_MAP_TYPE_UNSPEC = 0,
  BPF_MAP_TYPE_HASH = 1,
  BPF_MAP_TYPE_ARRAY = 2,
};
#endif

#ifndef BPF_ANY
#define BPF_ANY 0
#define BPF_NOEXIST 1
#define BPF_EXIST 2
#endif

#ifndef NULL
#define NULL ((void *)0)
#endif

static void *(*bpf_map_lookup_elem)(void *map, const void *key) = (void *)1;
static long (*bpf_map_update_elem)(void *map, const void *key, const void *value,
                                   __u64 flags) = (void *)2;
static __u64 (*bpf_get_current_pid_tgid)(void) = (void *)14;
static long (*bpf_trace_printk)(const char *fmt, __u32 fmt_size, ...) = (void *)6;

#ifndef bpf_printk
#define bpf_printk(fmt, ...)                       \
  ({                                               \
    char ____fmt[] = fmt;                          \
    bpf_trace_printk(____fmt, sizeof(____fmt), ##__VA_ARGS__); \
  })
#endif

struct pt_regs;

#endif /* SYMBOTREE_BPF_HELPERS_MIN_H */
