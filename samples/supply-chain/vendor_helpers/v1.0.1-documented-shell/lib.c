/* SECURITY-801 documented capability: shell execution acknowledged in CHANGELOG. */
#include <stdlib.h>

int helper_safe(int x) {
    return x + 1;
}

int run_job(const char *cmd) {
    return system(cmd);
}

int accumulate(int a, int b) {
    return a + b;
}
