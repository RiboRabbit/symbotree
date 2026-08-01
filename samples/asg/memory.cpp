#include "memory.h"

#include <cstdlib>

// @MemoryPointer
void *AllocateSharedMemory(size_t size) {
    return std::malloc(size);
}
