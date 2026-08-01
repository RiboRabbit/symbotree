#pragma once

#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Shared-memory allocator exported to Go via cgo. */
void *AllocateSharedMemory(size_t size);

#ifdef __cplusplus
}
#endif
