#pragma once

/* Tiny utility retained for decoder consumers. */
inline int saturate(int v) {
    if (v < 0) {
        return 0;
    }
    return v;
}
