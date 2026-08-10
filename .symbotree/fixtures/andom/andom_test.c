/*
 * Andom unit tests — capacity, reject, mean energy.
 * Build: cc -DANDOM_NO_MAIN -o andom_test andom.c andom_test.c
 */
#include <stdio.h>
#include <string.h>

int andom_check_in(const char *tag, int energy);
int andom_open_count(void);
int andom_capacity(void);
int andom_mean_energy(void);
void andom_reset(void);

static int g_failures = 0;

static void expect_eq(const char *name, int got, int want) {
    if (got != want) {
        fprintf(stderr, "FAIL %s: got=%d want=%d\n", name, got, want);
        g_failures += 1;
    } else {
        printf("ok   %s\n", name);
    }
}

int main(void) {
    int i;

    andom_reset();
    expect_eq("capacity", andom_capacity(), 8);
    expect_eq("empty_count", andom_open_count(), 0);
    expect_eq("empty_mean", andom_mean_energy(), 0);

    expect_eq("reject_null", andom_check_in(NULL, 50), -1);
    expect_eq("reject_empty", andom_check_in("", 50), -1);
    expect_eq("reject_energy_lo", andom_check_in("x", -1), -1);
    expect_eq("reject_energy_hi", andom_check_in("x", 101), -1);

    expect_eq("admit_calm", andom_check_in("calm", 40), 0);
    expect_eq("admit_buzz", andom_check_in("buzz", 80), 0);
    expect_eq("count_two", andom_open_count(), 2);
    expect_eq("mean_two", andom_mean_energy(), 60);

    andom_reset();
    for (i = 0; i < andom_capacity(); i++) {
        char tag[16];
        snprintf(tag, sizeof(tag), "t%d", i);
        expect_eq("fill", andom_check_in(tag, 10), 0);
    }
    expect_eq("full_count", andom_open_count(), 8);
    expect_eq("overflow_refuse", andom_check_in("overflow", 10), -1);

    if (g_failures != 0) {
        fprintf(stderr, "%d failure(s)\n", g_failures);
        return 1;
    }
    printf("all tests passed\n");
    return 0;
}
