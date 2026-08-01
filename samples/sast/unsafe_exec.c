/* CI-1003 baseline fixture for incremental differential SAST. */
#include <stdlib.h>

int helper_safe(int x) {
    return x + 1;
}

int run_job(const char *cmd) {
    /* Unsanitized command execution - must fail the SAST check. */
    return system(cmd);
}

int main(void) {
    return run_job("echo ok");
}
