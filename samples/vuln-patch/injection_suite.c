/* SECURITY-802 fixture: five known injection / overflow sites for surgical
 * AST patching. Surrounding comments and blank lines must survive Replace.
 */
#include <stdio.h>
#include <string.h>
#include <stdlib.h>

int execute_sql(const char *q);
int execute_sql_bound(const char *q, const char *param);

/* keep-me: surrounding comment before SQL injection site */

int RawSQLExecution(const char *user_id) {
    char query[256];
    snprintf(query, sizeof(query), "SELECT * FROM users WHERE id=%s", user_id);
    return execute_sql(query);
}

/* keep-me: surrounding comment before strcpy overflow site */

char* UnsafeStrCopy(char* dst, const char* src) {
    strcpy(dst, src);
    return dst;
}

/* keep-me: blank line above strcat site stays put */

char* UnsafeStrCat(char* dst, const char* src) {
    /* Distinct AST shape from UnsafeStrCopy so H_node differs. */
    if (dst == 0) {
        return dst;
    }
    strcat(dst, src);
    return dst;
}

int UnsafeBufferSprintf(char* dst, const char* src) {
    sprintf(dst, "%s", src);
    return 0;
}

void* UnsafeUserCopy(void* dst, const void* src, size_t n) {
    if (n == 0) {
        return dst;
    }
    return memcpy(dst, src, n);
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
    char buf[64];
    (void)UnsafeStrCopy(buf, "x");
    (void)UnsafeStrCat(buf, "y");
    (void)UnsafeBufferSprintf(buf, "z");
    (void)UnsafeUserCopy(buf, "w", 1);
    return RawSQLExecution("1");
}
