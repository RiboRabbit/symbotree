/* DECODER-504 fixture: complex nested subtree excision + Stage 4 Deny.
 *
 * Intentionally nested call graph so Excise of CascadeTarget pulls a deep
 * AST cone. Pair with a Z3 / OfflineSmt timeout (ENGINE-403 Cascading
 * Constraint Fallback) mid-surgery to exercise O(1) AST memory rollback:
 * durable file bytes and SQLite H_cached must match the pre-surgery baseline.
 */
#include <stdio.h>
#include <string.h>

int risk_check(int exposure);
int order_execute(int qty);

static int nest_leaf_a(int x) { return x + 1; }
static int nest_leaf_b(int x) { return x + 2; }
static int nest_leaf_c(int x) { return x + 3; }
static int nest_mid_a(int x) { return nest_leaf_a(x) + nest_leaf_b(x); }
static int nest_mid_b(int x) { return nest_leaf_b(x) + nest_leaf_c(x); }
static int nest_deep(int x) {
    int a = nest_mid_a(x);
    int b = nest_mid_b(x);
    if (a > b) {
        return a - b;
    }
    return b - a;
}

/* Complex subtree targeted by Excise during the rollback DoD. */
int CascadeTarget(const char *user_id) {
    char query[256];
    int depth = nest_deep((int)strlen(user_id));
    if (risk_check(depth) != 0) {
        return -1;
    }
    snprintf(query, sizeof(query), "SELECT * FROM cascade WHERE id=%s", user_id);
    (void)query;
    return order_execute(depth);
}

int risk_check(int exposure) {
    if (exposure < 0) {
        return -1;
    }
    return 0;
}

int order_execute(int qty) {
    return qty;
}

int sibling_keep(void) {
    /* Formatting-sensitive sibling — must survive rollback byte-identical. */
	return 42;
}

int main(void) {
    return CascadeTarget("1") + sibling_keep();
}
