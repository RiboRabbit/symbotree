/* CI-1003 baseline fixture for incremental differential SAST. */
#include <stdlib.h>

int helper_safe(int x) {
    return x + 1;
}

int run_job(const char *cmd) {
    (void)cmd;
    return helper_safe(0);
}

int main(void) {
    return run_job("echo ok");
}
