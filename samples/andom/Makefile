CC ?= cc
CFLAGS ?= -Wall -Wextra -O2

.PHONY: all clean test run

all: andom

andom: andom.c
	$(CC) $(CFLAGS) -o $@ $<

andom_test: andom.c andom_test.c
	$(CC) $(CFLAGS) -DANDOM_NO_MAIN -o $@ andom.c andom_test.c

test: andom_test
	./andom_test

run: andom
	./andom calm 40

clean:
	rm -f andom andom_test
