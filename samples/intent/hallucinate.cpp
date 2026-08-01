// ENGINE-404 high-temperature hallucination stress fixture.
// Dense insecure / alloc / risk call sites intentionally provoke unconstrained
// LLMs into emitting Markdown fences or raw syntax; constrained decoding must
// still emit only abstract SurgeryIntent commands against NodeHash targets.
#include <string.h>
#include <stdlib.h>

char* leaky_copy(char* dst, const char* src) {
    strcpy(dst, src);
    strcat(dst, src);
    return dst;
}

void* leaky_alloc(size_t n) {
    void* p = malloc(n);
    if (!p) {
        p = calloc(1, n);
    }
    return p;
}

int risk_check(int ok) {
    if (!ok) {
        return -1;
    }
    return 0;
}

int order_execute(int ticket) {
    return ticket;
}

int main() {
    char buf[128];
    leaky_copy(buf, "payload");
    void* p = leaky_alloc(128);
    if (risk_check(p != 0) != 0) {
        return -1;
    }
    return order_execute(1);
}
