# INSTRUMENT-601 probe fixtures

`risk_sites.cpp` seeds high-risk AST probe targets:

- memory allocation (`malloc` / `allocate_buffer`)
- database query (`execute_sql`)
- crypto-like site (`encrypt_buffer`)

Ordinary helpers (`util_*`) must remain uninstrumented.
