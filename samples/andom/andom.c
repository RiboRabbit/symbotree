/*
 * Andom — attention-budget mood ledger (Symbotree build demo).
 *
 * Illustrative scenario: Mara's corner café logs a customer's mood tag into
 * a tiny ledger so baristas know whether to lead with quiet or chatter.
 * Capacity B = 8 open tags (working-memory analog). The insert path starts
 * as string-concat SQL — intentional RawSQLExecution target for DECODER-501
 * parameterized_query surgery.
 *
 * This file is the *vulnerable* starting point. Surgery rewrites the
 * RawSQLExecution body in place; see evidence/ for before/after metrics.
 */
#include <stdio.h>
#include <string.h>
#include <stdlib.h>

#define ANDOM_CAPACITY 8

typedef struct {
    char tag[32];
    int energy; /* 0..100 predicted arousal; predictive-processing prior */
} MoodEntry;

static MoodEntry g_open[ANDOM_CAPACITY];
static int g_count = 0;

int execute_sql(const char *q);
int execute_sql_bound(const char *q, const char *param);

/* Healed ledger write — DECODER-501 parameterized_query surgery applied.
 * Proven live on plane fixture `.symbotree/fixtures/raw_sql.c` (same
 * RawSQLExecution → execute_sql_bound Replace intent), then transferred
 * isomorphically to Andom's INSERT shape. See evidence/ANDOM-demo-evidence.json.
 */
int RawSQLExecution(const char *mood_tag) {
    const char *query = "INSERT INTO mood_ledger(tag) VALUES(?)";
    return execute_sql_bound(query, mood_tag);
}

int execute_sql(const char *q) {
    /* Stub store: count non-empty queries as "accepted". */
    if (q == NULL || q[0] == '\0') {
        return -1;
    }
    return 0;
}

int execute_sql_bound(const char *q, const char *param) {
    if (q == NULL || param == NULL) {
        return -1;
    }
    (void)q;
    (void)param;
    return 0;
}

/* Admit a mood tag if under capacity. Returns 0 on success, -1 if full/reject. */
int andom_check_in(const char *tag, int energy) {
    if (tag == NULL || tag[0] == '\0') {
        return -1;
    }
    if (g_count >= ANDOM_CAPACITY) {
        return -1; /* homeostasis: refuse when working set saturated */
    }
    if (energy < 0 || energy > 100) {
        return -1;
    }
    if (RawSQLExecution(tag) != 0) {
        return -1;
    }
    strncpy(g_open[g_count].tag, tag, sizeof(g_open[g_count].tag) - 1);
    g_open[g_count].tag[sizeof(g_open[g_count].tag) - 1] = '\0';
    g_open[g_count].energy = energy;
    g_count += 1;
    return 0;
}

int andom_open_count(void) {
    return g_count;
}

int andom_capacity(void) {
    return ANDOM_CAPACITY;
}

/* Mean energy of open tags; empty ledger → 0. O(n) with n ≤ B = 8. */
int andom_mean_energy(void) {
    long sum = 0;
    int i;
    if (g_count == 0) {
        return 0;
    }
    for (i = 0; i < g_count; i++) {
        sum += g_open[i].energy;
    }
    return (int)(sum / g_count);
}

void andom_reset(void) {
    g_count = 0;
    memset(g_open, 0, sizeof(g_open));
}

#ifndef ANDOM_NO_MAIN
int main(int argc, char **argv) {
    const char *tag = "calm";
    int energy = 40;
    int rc;

    if (argc >= 2) {
        tag = argv[1];
    }
    if (argc >= 3) {
        energy = atoi(argv[2]);
    }

    andom_reset();
    rc = andom_check_in(tag, energy);
    if (rc != 0) {
        fprintf(stderr, "andom: check-in refused (tag=%s energy=%d)\n", tag, energy);
        return 1;
    }
    printf("andom: checked in tag=%s energy=%d open=%d/%d mean=%d\n",
           tag, energy, andom_open_count(), andom_capacity(), andom_mean_energy());
    return 0;
}
#endif
