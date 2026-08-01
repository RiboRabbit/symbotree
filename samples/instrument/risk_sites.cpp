// INSTRUMENT-601 high-risk AST fixture: memory alloc, DB query, crypto site.
// Ordinary helpers must NOT receive probes (selective attach only).

#include <cstdlib>
#include <cstring>
#include <cstdio>

__attribute__((noinline)) void *allocate_buffer(size_t n) {
    // High-risk: memory allocation
    return std::malloc(n);
}

__attribute__((noinline)) int execute_sql(const char *query) {
    // High-risk: database query
    return (int)std::strlen(query);
}

__attribute__((noinline)) int encrypt_buffer(unsigned char *buf, int n) {
    // High-risk: crypto-like operation
    int acc = 0;
    for (int i = 0; i < n; ++i) {
        acc = (acc * 131 + buf[i]) & 0xff;
        buf[i] = (unsigned char)acc;
    }
    return acc;
}

__attribute__((noinline)) int util_helper(int x) { return x + 1; }
__attribute__((noinline)) int util_other(int x) { return x * 2; }
__attribute__((noinline)) int util_noise(int x) { return x ^ 3; }

int main() {
    void *p = allocate_buffer(64);
    int q = execute_sql("SELECT id FROM users WHERE id = 1");
    unsigned char buf[8] = {1, 2, 3, 4, 5, 6, 7, 8};
    int c = encrypt_buffer(buf, 8);
    int v = util_helper(1) + util_other(2) + util_noise(3);
    std::free(p);
    return (q + c + v) == 0;
}
