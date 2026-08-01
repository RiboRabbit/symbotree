// ENGINE-403 Bounded Model Checking / time-budget fixture.
// Intentionally large structural surface (many sibling helpers) so BMC must
// localize SMT validation to the modified subtree (parent + children) and
// exclude unrelated global application state. Pair with
// `symbotree intent --smt-gate --inject-np-hard` to force the 50ms abort +
// Cascading Constraint Fallback path.

int risk_check(int exposure) {
    if (exposure < 0) {
        return -1;
    }
    if (exposure > 1000000) {
        return -2;
    }
    return 0;
}

int order_execute(int qty) {
    return qty;
}

static int helper_global_a(int x) { return x + 1; }
static int helper_global_b(int x) { return x + 2; }
static int helper_global_c(int x) { return x + 3; }
static int helper_global_d(int x) { return x + 4; }
static int helper_global_e(int x) { return x + 5; }
static int helper_global_f(int x) { return x + 6; }
static int helper_global_g(int x) { return x + 7; }
static int helper_global_h(int x) { return x + 8; }
static int helper_global_i(int x) { return x + 9; }
static int helper_global_j(int x) { return x + 10; }
static int helper_global_k(int x) { return x + 11; }
static int helper_global_l(int x) { return x + 12; }
static int helper_global_m(int x) { return x + 13; }
static int helper_global_n(int x) { return x + 14; }
static int helper_global_o(int x) { return x + 15; }
static int helper_global_p(int x) { return x + 16; }

int main() {
    int acc = 0;
    acc += helper_global_a(1);
    acc += helper_global_b(1);
    acc += helper_global_c(1);
    acc += helper_global_d(1);
    acc += helper_global_e(1);
    acc += helper_global_f(1);
    acc += helper_global_g(1);
    acc += helper_global_h(1);
    acc += helper_global_i(1);
    acc += helper_global_j(1);
    acc += helper_global_k(1);
    acc += helper_global_l(1);
    acc += helper_global_m(1);
    acc += helper_global_n(1);
    acc += helper_global_o(1);
    acc += helper_global_p(1);
    if (risk_check(acc) != 0) {
        return -1;
    }
    return order_execute(acc);
}
