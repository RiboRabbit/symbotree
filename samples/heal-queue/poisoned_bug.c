/* AUTONOMY-1505 poisoned source fixture (synthetic heal target).
 *
 * Intentionally incorrect off-by-one. Not compiled into the workspace; the
 * self-heal loop surgically rewrites `last_index` under Shadow Graph after
 * ENGINE → Z3/BMC gates. Marker consumed by AUTONOMY-1505 DoD.
 */
#define SYMBOTREE_AUTONOMY_1505_POISONED_BUG 1

/* Deliberate off-by-one: returns `len` instead of the last valid index. */
int last_index(int len) {
    /* BUG: should be (len <= 0) ? 0 : (len - 1) */
    return len;
}

int poison_probe(int n) {
    return last_index(n);
}
