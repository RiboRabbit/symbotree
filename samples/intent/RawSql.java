/* AGENT-3704 fixture: RawSQLExecution → parameterized_query surgery (Java). */
class RawSql {
    static int execute_sql(String q) {
        return 0;
    }

    static int execute_sql_bound(String q, String param) {
        return 0;
    }

    /* Vulnerable concatenation site targeted by structural SurgeryIntent. */
    static int RawSQLExecution(String userId) throws Exception {
        String query = "SELECT * FROM users WHERE id=" + userId;
        return execute_sql(query);
    }
}
