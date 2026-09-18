//! Abstract Semantic Graph contracts (PARSER-104).
//!
//! Cross-language boundary mapping elevates per-file ASTs into a unified
//! directed graph. Tree edges remain `ast_child` in the SQLite cache; ASG
//! edges use dedicated [`AsgEdgeType`] values so they never overload
//! `nodes.parent_node_id`.

use serde::{Deserialize, Serialize};

use crate::Language;

/// LSP [`SymbolKind`](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#symbolKind)
/// numeric codes used by the unified ASG symbol table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum LspSymbolKind {
    File = 1,
    Module = 2,
    Namespace = 3,
    Package = 4,
    Class = 5,
    Method = 6,
    Property = 7,
    Field = 8,
    Constructor = 9,
    Enum = 10,
    Interface = 11,
    Function = 12,
    Variable = 13,
    Constant = 14,
    String = 15,
    Number = 16,
    Boolean = 17,
    Array = 18,
    Object = 19,
    Key = 20,
    Null = 21,
    EnumMember = 22,
    Struct = 23,
    Event = 24,
    Operator = 25,
    TypeParameter = 26,
}

impl LspSymbolKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Module => "module",
            Self::Namespace => "namespace",
            Self::Package => "package",
            Self::Class => "class",
            Self::Method => "method",
            Self::Property => "property",
            Self::Field => "field",
            Self::Constructor => "constructor",
            Self::Enum => "enum",
            Self::Interface => "interface",
            Self::Function => "function",
            Self::Variable => "variable",
            Self::Constant => "constant",
            Self::String => "string",
            Self::Number => "number",
            Self::Boolean => "boolean",
            Self::Array => "array",
            Self::Object => "object",
            Self::Key => "key",
            Self::Null => "null",
            Self::EnumMember => "enum_member",
            Self::Struct => "struct",
            Self::Event => "event",
            Self::Operator => "operator",
            Self::TypeParameter => "type_parameter",
        }
    }

    pub fn from_u8(value: u8) -> Option<Self> {
        Some(match value {
            1 => Self::File,
            2 => Self::Module,
            3 => Self::Namespace,
            4 => Self::Package,
            5 => Self::Class,
            6 => Self::Method,
            7 => Self::Property,
            8 => Self::Field,
            9 => Self::Constructor,
            10 => Self::Enum,
            11 => Self::Interface,
            12 => Self::Function,
            13 => Self::Variable,
            14 => Self::Constant,
            15 => Self::String,
            16 => Self::Number,
            17 => Self::Boolean,
            18 => Self::Array,
            19 => Self::Object,
            20 => Self::Key,
            21 => Self::Null,
            22 => Self::EnumMember,
            23 => Self::Struct,
            24 => Self::Event,
            25 => Self::Operator,
            26 => Self::TypeParameter,
            _ => return None,
        })
    }
}

/// WORLD-4011 honesty stamp on a directed edge. Surgery bind is EXTRACTED only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "UPPERCASE")]
pub enum EdgeConfidence {
    /// Explicit in the source AST (import path, qualified call to a cached decl).
    #[default]
    Extracted,
    /// Name resolved uniquely in another file; no explicit import AST.
    Inferred,
    /// Zero or N>1 candidates. Never a traversable hop or surgery address.
    Ambiguous,
}

impl EdgeConfidence {
    pub const EXTRACTED: &'static str = "EXTRACTED";
    pub const INFERRED: &'static str = "INFERRED";
    pub const AMBIGUOUS: &'static str = "AMBIGUOUS";

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Extracted => Self::EXTRACTED,
            Self::Inferred => Self::INFERRED,
            Self::Ambiguous => Self::AMBIGUOUS,
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            Self::EXTRACTED => Some(Self::Extracted),
            Self::INFERRED => Some(Self::Inferred),
            Self::AMBIGUOUS => Some(Self::Ambiguous),
            _ => None,
        }
    }

    /// INFERRED / AMBIGUOUS hashes are identity-only — never `execute_ast_surgery` targets.
    pub fn allows_surgery_bind(self) -> bool {
        matches!(self, Self::Extracted)
    }
}

/// Non-tree edge kinds stored in `edges.edge_type` (never `ast_child`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AsgEdgeType {
    /// Caller in language A invokes a foreign symbol in language B (FFI / cgo / JNI).
    FfiCall,
    /// Import / linkage declaration that binds a foreign unit.
    Imports,
    /// Shared-memory or pointer hand-off across a language boundary.
    SharedMemory,
    /// QUANT-901: Python quant kernel maps onto a generated C++ equivalent.
    TranslatesTo,
    /// WORLD-4011: same-language call resolved across files.
    Calls,
    /// WORLD-4011: type/class inheritance across files.
    Inherits,
    /// WORLD-4011: mixin / trait inclusion across files.
    MixesIn,
    /// WORLD-4015: SCIP occurrence adapter into CACHE-201. Never `H_node` identity.
    ScipRef,
}

impl AsgEdgeType {
    pub const AST_CHILD: &'static str = "ast_child";

    pub fn as_str(self) -> &'static str {
        match self {
            Self::FfiCall => "ffi_call",
            Self::Imports => "imports",
            Self::SharedMemory => "shared_memory",
            Self::TranslatesTo => "translates_to",
            Self::Calls => "calls",
            Self::Inherits => "inherits",
            Self::MixesIn => "mixes_in",
            Self::ScipRef => "scip_ref",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "ffi_call" => Some(Self::FfiCall),
            "imports" => Some(Self::Imports),
            "shared_memory" => Some(Self::SharedMemory),
            "translates_to" => Some(Self::TranslatesTo),
            "calls" => Some(Self::Calls),
            "inherits" => Some(Self::Inherits),
            "mixes_in" => Some(Self::MixesIn),
            "scip_ref" => Some(Self::ScipRef),
            _ => None,
        }
    }

    pub fn is_asg(value: &str) -> bool {
        value != Self::AST_CHILD && Self::parse(value).is_some()
    }
}

/// One endpoint of an ASG edge, addressed by cache `(path, node_id)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AsgEndpoint {
    pub path: String,
    pub language: Language,
    pub node_id: u64,
    pub symbol: String,
    /// Semantic anchors such as `Handler` / `MemoryPointer` (without `@`).
    #[serde(default)]
    pub anchors: Vec<String>,
}

/// Directed ASG edge ready to persist into the cache `edges` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AsgEdge {
    pub edge_type: AsgEdgeType,
    pub from: AsgEndpoint,
    pub to: AsgEndpoint,
    pub ordinal: i64,
}

/// Unified symbol-table entry referencing an LSP symbol kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AsgSymbol {
    pub name: String,
    pub language: Language,
    pub kind: LspSymbolKind,
    pub path: String,
    pub node_id: u64,
    #[serde(default)]
    pub anchors: Vec<String>,
    /// Foreign-callable name when this symbol is exported across an FFI boundary.
    #[serde(default)]
    pub export_name: Option<String>,
}

/// Full ASG mapping result: symbol table + directed boundary edges.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AsgMapping {
    pub symbols: Vec<AsgSymbol>,
    pub edges: Vec<AsgEdge>,
}

impl AsgMapping {
    /// Human-readable connections of the form
    /// `Symbol Go(@Handler) -> Symbol C++(@MemoryPointer)`.
    pub fn connection_labels(&self) -> Vec<String> {
        self.edges
            .iter()
            .map(|edge| {
                format!(
                    "Symbol {}({}) -> Symbol {}({})",
                    display_language(edge.from.language),
                    format_anchors(&edge.from.anchors, &edge.from.symbol),
                    display_language(edge.to.language),
                    format_anchors(&edge.to.anchors, &edge.to.symbol),
                )
            })
            .collect()
    }
}

fn display_language(language: Language) -> &'static str {
    match language {
        Language::Python => "Python",
        Language::Rust => "Rust",
        Language::Javascript => "JavaScript",
        Language::Typescript => "TypeScript",
        Language::Tsx => "TSX",
        Language::Cpp => "C++",
        Language::Go => "Go",
        Language::Java => "Java",
        Language::Kotlin => "Kotlin",
        Language::Xml => "XML",
        Language::Sql => "SQL",
        Language::Html => "HTML",
        Language::Css => "CSS",
        Language::Json => "JSON",
        Language::Yaml => "YAML",
        Language::Php => "PHP",
        Language::Ruby => "Ruby",
        Language::Csharp => "C#",
        Language::Elixir => "Elixir",
        Language::Scala => "Scala",
        Language::Lua => "Lua",
        Language::Bash => "Bash",
        Language::Toml => "TOML",
        Language::Markdown => "Markdown",
        Language::Protobuf => "Protobuf",
        Language::Svelte => "Svelte",
        Language::EmbeddedTemplate => "EmbeddedTemplate",
        Language::Make => "Make",
        Language::Properties => "Properties",
        Language::Groovy => "Groovy",
        Language::Ini => "INI",
        Language::Haskell => "Haskell",
        Language::Unknown => "Unknown",
    }
}

fn format_anchors(anchors: &[String], fallback: &str) -> String {
    if anchors.is_empty() {
        fallback.to_string()
    } else {
        anchors
            .iter()
            .map(|a| format!("@{a}"))
            .collect::<Vec<_>>()
            .join(",")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connection_label_matches_parser_104_dod() {
        let mapping = AsgMapping {
            symbols: Vec::new(),
            edges: vec![AsgEdge {
                edge_type: AsgEdgeType::FfiCall,
                from: AsgEndpoint {
                    path: "handler.go".into(),
                    language: Language::Go,
                    node_id: 1,
                    symbol: "Handler".into(),
                    anchors: vec!["Handler".into()],
                },
                to: AsgEndpoint {
                    path: "memory.cpp".into(),
                    language: Language::Cpp,
                    node_id: 2,
                    symbol: "AllocateSharedMemory".into(),
                    anchors: vec!["MemoryPointer".into()],
                },
                ordinal: 0,
            }],
        };
        assert_eq!(
            mapping.connection_labels(),
            vec!["Symbol Go(@Handler) -> Symbol C++(@MemoryPointer)".to_string()]
        );
    }

    #[test]
    fn asg_edge_type_never_collides_with_ast_child() {
        assert_ne!(AsgEdgeType::FfiCall.as_str(), AsgEdgeType::AST_CHILD);
        assert!(!AsgEdgeType::is_asg(AsgEdgeType::AST_CHILD));
        assert!(AsgEdgeType::is_asg("ffi_call"));
        assert!(AsgEdgeType::is_asg("calls"));
        assert!(AsgEdgeType::is_asg("inherits"));
        assert!(AsgEdgeType::is_asg("mixes_in"));
        assert!(AsgEdgeType::is_asg("scip_ref"));
        assert_ne!(AsgEdgeType::ScipRef.as_str(), AsgEdgeType::AST_CHILD);
        assert!(EdgeConfidence::Extracted.allows_surgery_bind());
        assert!(!EdgeConfidence::Inferred.allows_surgery_bind());
        assert!(!EdgeConfidence::Ambiguous.allows_surgery_bind());
        assert_eq!(
            EdgeConfidence::parse("INFERRED"),
            Some(EdgeConfidence::Inferred)
        );
    }
}
