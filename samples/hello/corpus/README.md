# PARSER-101 polyglot corpus

Open-source-style benchmark fixtures for the unified Tree-sitter API.

Each language directory contains **10** files. The corpus covers the PARSER-101
target stack (Python, C++, Go, Kotlin, Java, Rust, XML, SQL) plus the already
wired JavaScript grammar, the CTXPACK-1901 TypeScript / TSX grammars, and the
PARSER-105 web-application grammars (HTML, CSS, JSON, YAML, PHP) plus
full-stack backends and config (Ruby, C#, Elixir, Scala, Lua, Bash, TOML,
Markdown, Protobuf, Svelte, ERB/EJS, Make, Properties, Groovy, INI, Haskell).

The `typescript/` and `tsx/` fixtures exercise TS-specific structure —
interfaces, type aliases, enums, generics, decorators, abstract classes,
namespaces / ambient declarations, and JSX for `.tsx` — rather than JavaScript
with type annotations bolted on, so STREAM-301 classification and STREAM-303
anchoring are measured on real TypeScript shapes.

Files intentionally include comments and irregular whitespace so CACHE/DECODER
consumers can assert surrounding context via retained byte offsets.
