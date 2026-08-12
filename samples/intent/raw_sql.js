// AGENT-3704 fixture: RawSQLExecution → parameterized_query surgery (JavaScript).

function executeSql(q) {
  return 0;
}

function executeSqlBound(q, param) {
  return 0;
}

/** Vulnerable concatenation site targeted by structural SurgeryIntent. */
function RawSQLExecution(userId) {
  const query = "SELECT * FROM users WHERE id=" + userId;
  return executeSql(query);
}

module.exports = { RawSQLExecution, executeSql, executeSqlBound };
