/* DECODER-503 fixture: concurrent parent/child surgery race.
 *
 * Agent A deletes the parent function_definition below.
 * Agent B alters the parameter_declaration inside that function.
 * Topological DAG locking must process the child before the parent and
 * leave a syntactically valid translation unit.
 */
#include <stdio.h>
#include <string.h>

int execute_sql(const char *q);
int execute_sql_bound(const char *q, const char *param);

int RaceTarget(const char *user_id) {
    char query[256];
    snprintf(query, sizeof(query), "SELECT * FROM users WHERE id=%s", user_id);
    return execute_sql(query);
}

int race_sibling_keep(void) {
    return 0;
}

int execute_sql(const char *q) {
    (void)q;
    return 0;
}

int execute_sql_bound(const char *q, const char *param) {
    (void)q;
    (void)param;
    return 0;
}

int main(void) {
    (void)race_sibling_keep;
    return 0;
}
