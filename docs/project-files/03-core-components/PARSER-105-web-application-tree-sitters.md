# PARSER-105 — Web-application Tree-sitter grammars

**Status:** Implemented  
**Depends on:** PARSER-101 (polyglot Tree-sitter frontend), CTXPACK-1901 (TS/TSX coverage pattern)

## Goal

Add market Tree-sitter grammars that help when working with web application
technologies — markup, stylesheets, JSON/YAML config, and PHP backends —
without touching the frozen STREAM-304 benchmark suite.

## Research (crates.io, tree-sitter 0.24 compatible)

The workspace pins `tree-sitter = "0.24"`. Grammar crates must expose the
`LANGUAGE` / `LANGUAGE_*` `LanguageFn` API used by the existing frontend.

| Language | Crate | Version | Why it was selected |
|---|---|---|---|
| HTML | `tree-sitter-html` | 0.23.x | Official grammar; `LANGUAGE`; `.html` / `.htm` |
| CSS | `tree-sitter-css` | 0.23.x | Official grammar. **Not** 0.25 (requires tree-sitter 0.25) |
| JSON | `tree-sitter-json` | 0.24.x | `package.json`, manifests, API payloads; exact 0.24 match |
| YAML | `tree-sitter-yaml` | 0.7.0 | Compose / CI / OpenAPI. Pinned `=0.7.0` — 0.7.2 targets tree-sitter 0.25 |
| PHP | `tree-sitter-php` | 0.23.11 | Server-rendered backends; last ABI-14 `LANGUAGE_PHP` crate |
| Ruby | `tree-sitter-ruby` | 0.23.1 | Rails / Rack backends |
| C# | `tree-sitter-c-sharp` | 0.23.1 | ASP.NET |
| Elixir | `tree-sitter-elixir` | 0.3.5 | Phoenix |
| Scala | `tree-sitter-scala` | 0.24.1 | Play / Akka HTTP |
| Lua | `tree-sitter-lua` | 0.2.0 | OpenResty |
| Bash | `tree-sitter-bash` | 0.23.3 | deploy / CI scripts |
| TOML | `tree-sitter-toml-ng` | 0.7.0 | Cargo / pyproject / service config |
| Markdown | `tree-sitter-md` | 0.3.2 | docs (0.5.1 is ABI 15) |
| Protobuf | `tree-sitter-proto` | 0.2.0 | gRPC / Connect contracts |
| Svelte | `tree-sitter-svelte-ng` | 1.0.2 | Svelte components |
| ERB / EJS | `tree-sitter-embedded-template` | 0.23.2 | server-rendered HTML templates |
| Make | `tree-sitter-make` | 1.1.1 | build / deploy |
| Properties | `tree-sitter-properties` | 0.3.0 | Spring config |
| Groovy | `tree-sitter-groovy` | 0.1.2 | Gradle |
| INI | `tree-sitter-ini` | 1.3.0 | service / PHP-style config |
| Haskell | `tree-sitter-haskell` | 0.23.1 | Yesod / Servant |

Deferred (incompatible or too immature for this pin):

- `tree-sitter-css` 0.25, `tree-sitter-yaml` 0.7.2, `tree-sitter-php` 0.24.2 — ABI 15 / tree-sitter 0.25
- `tree-sitter-graphql` 0.2.1 — ABI 15 only; 0.0.1 is the old 0.20 API
- `tree-sitter-scss` 1.0.0 — old `language()` API
- Vue crates — 0.0.x / 0.26-only bindings
- `tree-sitter-swift` 0.7.3, `tree-sitter-jinja2` 0.0.13, `tree-sitter-md` 0.5.1 — ABI 15
- `tree-sitter-containerfile` / HCL / Nginx / Prisma / PowerShell — ABI 15+ or old 0.20 API
- `tree-sitter-toml` 0.20 — old ABI (use `tree-sitter-toml-ng`)

## Integration

Same path as CTXPACK-1901:

1. Workspace + `symbotree-parser` dependencies
2. `Language` variants, `from_path`, `as_str`, ASG display names
3. `language_grammar` wiring (`LANGUAGE` / `LANGUAGE_PHP`)
4. Cache round-trip in `language_from_cached` (no silent `Unknown`)
5. STREAM-301 classification of **new-only** kinds — do not steal XML
   `element` or JS/TS `object` / `number`
6. PHP function / method symbols in the ASG table
7. Hello fixtures + 10-file PARSER-101 corpus per language
8. Orchestrator `POLYGLOT_CORPUS_LANGUAGES` / worker-pool smoke paths

Decoder greenfield / USDT / codegen stay on their existing `other => refuse`
arms. STREAM-304 `samples/benchmark` is unchanged.
