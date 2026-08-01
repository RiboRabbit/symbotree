#include "memory.h"

#include <cstdlib>

// Boilerplate mass so PageRank + 99% truncation would otherwise drop the
// isolated cross-language pointer below. util_N / main form the load-bearing
// hub; AllocateSharedMemory is never called from this translation unit.

int util_0(int x) { return x + 1; }
int util_1(int x) { return util_0(x) + 1; }
int util_2(int x) { return util_1(x) + 1; }
int util_3(int x) { return util_2(x) + 1; }
int util_4(int x) { return util_3(x) + 1; }
int util_5(int x) { return util_4(x) + 1; }
int util_6(int x) { return util_5(x) + 1; }
int util_7(int x) { return util_6(x) + 1; }
int util_8(int x) { return util_7(x) + 1; }
int util_9(int x) { return util_8(x) + 1; }
int util_10(int x) { return util_9(x) + 1; }
int util_11(int x) { return util_10(x) + 1; }
int util_12(int x) { return util_11(x) + 1; }
int util_13(int x) { return util_12(x) + 1; }
int util_14(int x) { return util_13(x) + 1; }
int util_15(int x) { return util_14(x) + 1; }
int util_16(int x) { return util_15(x) + 1; }
int util_17(int x) { return util_16(x) + 1; }
int util_18(int x) { return util_17(x) + 1; }
int util_19(int x) { return util_18(x) + 1; }
int util_20(int x) { return util_19(x) + 1; }
int util_21(int x) { return util_20(x) + 1; }
int util_22(int x) { return util_21(x) + 1; }
int util_23(int x) { return util_22(x) + 1; }
int util_24(int x) { return util_23(x) + 1; }
int util_25(int x) { return util_24(x) + 1; }
int util_26(int x) { return util_25(x) + 1; }
int util_27(int x) { return util_26(x) + 1; }
int util_28(int x) { return util_27(x) + 1; }
int util_29(int x) { return util_28(x) + 1; }

int orphan_a(int x) { return x; }
int orphan_b(int x) { return x; }
int orphan_c(int x) { return x; }
int orphan_d(int x) { return x; }
int orphan_e(int x) { return x; }

// Isolated risk gate — never called; must still survive 99% truncation.
int risk_check(int x) {
    if (x < 0) {
        return -1;
    }
    return x;
}

int main() {
    int v = 0;
    v = util_29(v);
    v = util_28(v);
    v = util_27(v);
    v = util_26(v);
    v = util_25(v);
    v = util_20(v);
    v = util_15(v);
    v = util_10(v);
    v = util_5(v);
    v = util_0(v);
    if (v > 0) {
        return util_29(v);
    }
    return util_0(0);
}

// @MemoryPointer
void *AllocateSharedMemory(size_t size) {
    return std::malloc(size);
}
