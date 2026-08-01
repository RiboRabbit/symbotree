# QA-1202 Agentic Evaluation Scenarios

Fifty synthetic multi-language fixtures (Python, C++, Go) seeded from
`samples/intent/` patterns (`raw_sql.c`, `vuln.cpp`) and Pandas-style
refactoring stubs.

| Category | Count | Directory |
| --- | ---: | --- |
| Vulnerability Patching (SQL injection, buffer overflow) | 35 | `vulnerability/` |
| Code Refactoring (Pandas-style → native compute) | 15 | `refactoring/` |

The harness loads `manifest.json` and drives each scenario through the Local
AST Surgery Decoder (`symbotree decode` / `patch` surfaces).
