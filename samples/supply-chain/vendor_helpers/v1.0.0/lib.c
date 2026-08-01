/* SECURITY-801 known-safe baseline for vendor_helpers@1.0.0 */
#include <stdlib.h>

int helper_safe(int x) {
    return x + 1;
}

int run_job(const char *cmd) {
    (void)cmd;
    return helper_safe(0);
}

int accumulate(int a, int b) {
    return a + b;
}
