/* LIVE-0007: session-allowlisted debug binary for attach_bpftime_probes smoke.
 * Built into .symbotree/fixtures/bpftime_attach_victim (ELF64 x86-64).
 * Provenance: gcc -O0 -g -Wall (see fixtures/README.md).
 * Not a kernel module; userspace attach target only.
 */
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

int main(void)
{
	for (int i = 0; i < 8; ++i) {
		void *p = malloc(256);
		if (p == NULL) {
			return 1;
		}
		usleep(1000);
		free(p);
	}
	return 0;
}
