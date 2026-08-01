/* SECURITY-801 benign minor bump: structural refactor only. */
#include <stdlib.h>

int helper_safe(int x) {
    /* Pure internal refactor — no network/disk/exec sinks. */
    int y = x;
    return y + 1;
}

int run_job(const char *cmd) {
    (void)cmd;
    return helper_safe(0);
}

int accumulate(int a, int b) {
    int sum = a + b;
    return sum;
}
