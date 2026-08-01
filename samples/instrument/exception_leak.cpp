// INSTRUMENT-602 fixture: deliberate heap leak hidden behind an unhandled
// catch-block exception path. Instrumentation must map the orphaned heap
// object back to #OBJ_SessionContext and report the AST path of the
// catch_clause that skipped release_buffer / free.

#include <cstdlib>
#include <stdexcept>

struct SessionContext {
    char payload[64];
};

__attribute__((noinline)) SessionContext *allocate_buffer(size_t n) {
    // High-risk memory allocation → structural identity #OBJ_SessionContext
    return (SessionContext *)std::malloc(n);
}

__attribute__((noinline)) void release_buffer(void *p) {
    std::free(p);
}

__attribute__((noinline)) void risky_throw(bool fail) {
    if (fail) {
        throw std::runtime_error("session boom");
    }
}

// Leak path: allocate SessionContext, throw inside try, catch returns
// without freeing — object remains orphaned past the try_statement lifecycle.
__attribute__((noinline)) int leak_on_catch(bool fail) {
    SessionContext *ctx = allocate_buffer(sizeof(SessionContext));
    try {
        risky_throw(fail);
        release_buffer(ctx);
        return 0;
    } catch (const std::exception &) {
        // Unhandled free branch: structural lifecycle ends without release.
        return -1;
    }
}

// Contrast: catch path releases the buffer (no orphan).
__attribute__((noinline)) int safe_on_catch(bool fail) {
    SessionContext *ctx = allocate_buffer(sizeof(SessionContext));
    try {
        risky_throw(fail);
    } catch (const std::exception &) {
        release_buffer(ctx);
        return -1;
    }
    release_buffer(ctx);
    return 0;
}

__attribute__((noinline)) int util_helper(int x) { return x + 1; }

int main() {
    int leaked = leak_on_catch(true);
    int safe = safe_on_catch(true);
    return (leaked + safe + util_helper(1)) == 0;
}
