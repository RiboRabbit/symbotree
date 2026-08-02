/* SETUP-004 attach target: short-lived malloc loop for rootless bpftime attach. */
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

int main(void)
{
	for (int i = 0; i < 50; ++i) {
		void *p = malloc(1024);
		if (p == NULL) {
			return 1;
		}
		usleep(50 * 1000);
		free(p);
	}
	return 0;
}
