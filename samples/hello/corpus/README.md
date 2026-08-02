# PARSER-101 polyglot corpus

Open-source-style benchmark fixtures for the unified Tree-sitter API.

Each language directory contains **10** files. The corpus covers the PARSER-101
target stack (Python, C++, Go, Kotlin, Java, Rust, XML, SQL) plus the already
wired JavaScript grammar.

Files intentionally include comments and irregular whitespace so CACHE/DECODER
consumers can assert surrounding context via retained byte offsets.
