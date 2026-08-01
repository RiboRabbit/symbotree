/* DECODER-502 fixture: poorly-formatted legacy source.
 * Irregular tabs/spaces and block comments MUST survive surgery
 * outside the targeted RawSQLExecution byte-range.
 */
#include <stdio.h>
#include <string.h>

int execute_sql(const char *q);
int execute_sql_bound(const char *q, const char *param);

/*	sibling ahead — tab after slash-star, keep verbatim	*/
int	sibling_keep(void)	{
	/* tab-indented block comment inside sibling */
  	return 0; /* mixed spaces+tabs before return */
}

/*
 * Irregular block comment with leading tab on this line
 * and spaced asterisks — formatting is load-bearing for fidelity.
 */
int	RawSQLExecution(const char *user_id)	{
	char query[256];
   snprintf(query, sizeof(query), "SELECT * FROM users WHERE id=%s", user_id);
		return execute_sql(query); /* double-tab before return */
}

/* trailing sibling with space-then-tab indent quirks */
int  sibling_also(void)
{
    /* four-space indent in a tab-heavy file */
	return 1;
}

int main(void) {
	return RawSQLExecution("1") + sibling_keep() + sibling_also();
}
