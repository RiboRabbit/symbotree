# AGENT-3704 fixture: RawSQLExecution → parameterized_query surgery (Python).


def execute_sql(q):
    return 0


def execute_sql_bound(q, param):
    return 0


def RawSQLExecution(user_id):
    query = "SELECT * FROM users WHERE id=" + str(user_id)
    return execute_sql(query)
