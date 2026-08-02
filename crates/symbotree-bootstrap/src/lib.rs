//! Self-hosting bootstrap pipeline (BOOTSTRAP-700).
//!
//! BOOTSTRAP-701 Stage 1 (Inception / Host Parse) ingests the active
//! Symbotree Rust/C++ repository through the standard multi-grammar parser,
//! materializes an internal SQLite AST node graph whose \(H_{node}\) values
//! match the physical codebase structure, and asserts line/function parity
//! between raw sources and the generated AST.

mod host_parse;

pub use host_parse::{
    assert_host_parity, count_raw_functions, count_raw_lines, discover_host_sources, host_parse,
    host_parse_repo, FileParity, HostParseOptions, HostParseReport, MappedEntity, MappedEntityKind,
    DEFAULT_HOST_SKIP_DIRS, HOST_SOURCE_EXTENSIONS,
};
