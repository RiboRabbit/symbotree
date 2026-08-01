#pragma once

#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Structurally isolated shared-memory pointer exported to Go via cgo
 * (STREAM-303 Semantic Anchor DoD fixture). */
void *AllocateSharedMemory(size_t size);

#ifdef __cplusplus
}
#endif
