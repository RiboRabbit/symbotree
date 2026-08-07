/* DECODER-501 fixture: RawSQLExecution → parameterized_query surgery. */
#include <stdio.h>
#include <string.h>

int execute_sql(const char *q);
int execute_sql_bound(const char *q, const char *param);

/* Vulnerable concatenation site targeted by structural SurgeryIntent. */
int RawSQLExecution(const char *user_id) {
    char query[256];
    snprintf(query, sizeof(query), "SELECT * FROM users WHERE id=%s", user_id);
    return execute_sql(query);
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
    return RawSQLExecution("1");
}
