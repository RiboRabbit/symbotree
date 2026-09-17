//! Shared contracts for the Symbotree neuro-symbolic AST pipeline.
//!
//! Architecture baseline: SPEC-SYMBOTREE-2026-V2-MASTER

pub mod asg;
pub mod hash;
pub mod mask;
pub mod residual;
pub mod telemetry;
pub mod vault;

pub use asg::{
    AsgEdge, AsgEdgeType, AsgEndpoint, AsgMapping, AsgSymbol, EdgeConfidence, LspSymbolKind,
};
pub use hash::{
    content_hash, content_hash_of, is_formatting_only_kind, leaf_text, rehash_node, rehash_subtree,
    structural_hash, structural_hash_of,
};
pub use mask::{
    audit_payload, mask_source, mask_token, AuditFinding, MaskPolicy, MaskedSource, SecretKind,
    MASK_PREFIX,
};
pub use telemetry::{
    install_telemetry_sink, telemetry_sink, telemetry_sink_installed, try_emit_telemetry,
    EmitResult, TelemetryEvent, TelemetryKind, TelemetrySink,
};
pub use vault::{SecretVault, VaultError};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Structural node hash \(H_{node}\) used for granular cache invalidation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NodeHash(pub String);

impl NodeHash {
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let digest = Sha256::digest(bytes);
        Self(hex::encode(digest))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Language identifiers supported by the multi-grammar frontend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    Python,
    Rust,
    Javascript,
    /// `.ts` / `.mts` / `.cts` (CTXPACK-1901).
    Typescript,
    /// `.tsx` — a distinct Tree-sitter grammar, not an alias of
    /// [`Language::Typescript`], because JSX changes the expression grammar.
    Tsx,
    Cpp,
    Go,
    Java,
    Kotlin,
    Xml,
    Sql,
    /// `.html` / `.htm` markup (PARSER-105).
    Html,
    /// `.css` stylesheets (PARSER-105).
    Css,
    /// `.json` / `.webmanifest` payloads and web manifests (PARSER-105).
    Json,
    /// `.yaml` / `.yml` deploy and API config (PARSER-105).
    Yaml,
    /// `.php` / `.phtml` server-rendered web backends (PARSER-105).
    Php,
    /// `.rb` / `.rake` — Rails and other Ruby web backends (PARSER-105).
    Ruby,
    /// `.cs` — ASP.NET / C# web backends (PARSER-105).
    Csharp,
    /// `.ex` / `.exs` — Phoenix (PARSER-105).
    Elixir,
    /// `.scala` / `.sc` — Play / Akka HTTP (PARSER-105).
    Scala,
    /// `.lua` — OpenResty / Nginx Lua (PARSER-105).
    Lua,
    /// `.sh` / `.bash` — deploy and CI scripts (PARSER-105).
    Bash,
    /// `.toml` — Cargo / pyproject / service config (PARSER-105).
    Toml,
    /// `.md` / `.markdown` — docs and READMEs (PARSER-105).
    Markdown,
    /// `.proto` — gRPC / Connect API contracts (PARSER-105).
    Protobuf,
    /// `.svelte` — Svelte components (PARSER-105).
    Svelte,
    /// `.erb` / `.ejs` — embedded HTML templates (PARSER-105).
    EmbeddedTemplate,
    /// `Makefile` / `.mk` (PARSER-105).
    Make,
    /// `.properties` — Spring / Java web config (PARSER-105).
    Properties,
    /// `.groovy` / `.gradle` — Gradle build scripts (PARSER-105).
    Groovy,
    /// `.ini` — service and PHP-style config (PARSER-105).
    Ini,
    /// `.hs` — Yesod / Servant (PARSER-105).
    Haskell,
    Unknown,
}

impl Language {
    pub fn from_path(path: &str) -> Self {
        let lower = path.to_ascii_lowercase();
        let file_name = lower.rsplit(['/', '\\']).next().unwrap_or(&lower);
        if lower.ends_with(".py") {
            Self::Python
        } else if lower.ends_with(".rs") {
            Self::Rust
        } else if lower.ends_with(".js") || lower.ends_with(".mjs") || lower.ends_with(".cjs") {
            Self::Javascript
        } else if lower.ends_with(".tsx") {
            Self::Tsx
        } else if lower.ends_with(".ts") || lower.ends_with(".mts") || lower.ends_with(".cts") {
            Self::Typescript
        } else if lower.ends_with(".cpp")
            || lower.ends_with(".cc")
            || lower.ends_with(".cxx")
            || lower.ends_with(".hpp")
            || lower.ends_with(".h")
            || lower.ends_with(".c")
        {
            Self::Cpp
        } else if lower.ends_with(".go") {
            Self::Go
        } else if lower.ends_with(".java") {
            Self::Java
        } else if lower.ends_with(".kt") || lower.ends_with(".kts") {
            Self::Kotlin
        } else if lower.ends_with(".xml") {
            Self::Xml
        } else if lower.ends_with(".sql") {
            Self::Sql
        } else if lower.ends_with(".html") || lower.ends_with(".htm") {
            Self::Html
        } else if lower.ends_with(".css") {
            Self::Css
        } else if lower.ends_with(".json") || lower.ends_with(".webmanifest") {
            Self::Json
        } else if lower.ends_with(".yaml") || lower.ends_with(".yml") {
            Self::Yaml
        } else if lower.ends_with(".php") || lower.ends_with(".phtml") {
            Self::Php
        } else if lower.ends_with(".rb") || lower.ends_with(".rake") {
            Self::Ruby
        } else if lower.ends_with(".cs") {
            Self::Csharp
        } else if lower.ends_with(".ex") || lower.ends_with(".exs") {
            Self::Elixir
        } else if lower.ends_with(".scala") || lower.ends_with(".sc") {
            Self::Scala
        } else if lower.ends_with(".lua") {
            Self::Lua
        } else if lower.ends_with(".sh") || lower.ends_with(".bash") {
            Self::Bash
        } else if lower.ends_with(".toml") {
            Self::Toml
        } else if lower.ends_with(".md") || lower.ends_with(".markdown") {
            Self::Markdown
        } else if lower.ends_with(".proto") {
            Self::Protobuf
        } else if lower.ends_with(".svelte") {
            Self::Svelte
        } else if lower.ends_with(".erb") || lower.ends_with(".ejs") {
            Self::EmbeddedTemplate
        } else if file_name == "makefile" || file_name == "gnumakefile" || lower.ends_with(".mk") {
            Self::Make
        } else if lower.ends_with(".properties") {
            Self::Properties
        } else if lower.ends_with(".groovy") || lower.ends_with(".gradle") {
            Self::Groovy
        } else if lower.ends_with(".ini") {
            Self::Ini
        } else if lower.ends_with(".hs") {
            Self::Haskell
        } else {
            Self::Unknown
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Python => "python",
            Self::Rust => "rust",
            Self::Javascript => "javascript",
            Self::Typescript => "typescript",
            Self::Tsx => "tsx",
            Self::Cpp => "cpp",
            Self::Go => "go",
            Self::Java => "java",
            Self::Kotlin => "kotlin",
            Self::Xml => "xml",
            Self::Sql => "sql",
            Self::Html => "html",
            Self::Css => "css",
            Self::Json => "json",
            Self::Yaml => "yaml",
            Self::Php => "php",
            Self::Ruby => "ruby",
            Self::Csharp => "csharp",
            Self::Elixir => "elixir",
            Self::Scala => "scala",
            Self::Lua => "lua",
            Self::Bash => "bash",
            Self::Toml => "toml",
            Self::Markdown => "markdown",
            Self::Protobuf => "protobuf",
            Self::Svelte => "svelte",
            Self::EmbeddedTemplate => "embedded_template",
            Self::Make => "make",
            Self::Properties => "properties",
            Self::Groovy => "groovy",
            Self::Ini => "ini",
            Self::Haskell => "haskell",
            Self::Unknown => "unknown",
        }
    }
}

/// Serialized AST node retained with byte offsets for surgery fidelity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AstNode {
    pub id: u64,
    pub kind: String,
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_row: usize,
    pub start_column: usize,
    pub end_row: usize,
    pub end_column: usize,
    pub named: bool,
    pub children: Vec<AstNode>,
    /// \(H_{node}\): the structural hash (kind + ordered child structural
    /// hashes), invariant under formatting and renames. See [`hash`].
    pub hash: NodeHash,
    /// Structural hash refined with leaf token text, so semantically
    /// meaningful edits that preserve the AST shape are still detected.
    /// Defaults to empty when deserializing payloads written before
    /// CACHE-202.
    #[serde(default)]
    pub content_hash: NodeHash,
}

/// A credential that was replaced by a structural mask at the parser
/// boundary (CACHE-203).
///
/// Carries the mask, the *kind* of credential it stood for, and where it
/// sits in the masked source -- never the plaintext, which lives only in
/// the local encrypted [`vault`]. Downstream stages (the SQLite
/// `redactions` table, DECODER-500's surgery pass) key on the mask.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Redaction {
    /// Structural mask, e.g. `#CRED_a7f9b2`.
    pub mask: String,
    /// [`mask::SecretKind`] that matched, as a stable string.
    pub kind: String,
    /// Byte span of the mask **in the masked source**.
    pub start_byte: usize,
    pub end_byte: usize,
    /// Innermost AST node containing the mask, once the tree is built.
    pub node_id: Option<u64>,
}

/// Parsed source unit produced by the Tree-sitter frontend.
///
/// Everything here is derived from *masked* source: `root`'s spans and
/// hashes, and `source_hash`, all describe the text after CACHE-203
/// masking, so no field can carry a credential out of the process.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParseResult {
    pub path: String,
    pub language: Language,
    pub root: AstNode,
    pub node_count: usize,
    pub source_hash: NodeHash,
    /// Masks applied to this file, in source order. Empty for payloads
    /// written before CACHE-203.
    #[serde(default)]
    pub redactions: Vec<Redaction>,
}

/// AGENT-3706 novel-splice schema id (IR authority; never freeform source dumps).
pub const AST_SPLICE_SCHEMA: &str = "ast_splice_v1";
/// Reserved replacement_kind / op tag for the novel splice rail (not in \(K_{\mathrm{core}}\)).
pub const AST_SPLICE_KIND: &str = "ast_splice_v1";
/// Working-memory / attempt budget for generate–verify repair (not online SGD).
pub const MAX_SPLICE_REPAIR: u8 = 3;

/// Structural IR for [`SurgeryOp::AstSpliceV1`] (AGENT-3706).
///
/// Dual-rail with \(K_{\mathrm{core}}\): template kinds never carry this IR;
/// `ast_splice_v1` never uses template emitters. CST authority is `plan` +
/// `cst_kinds` (kind markers only) — not raw source dumps.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AstSpliceIr {
    /// Must equal [`AST_SPLICE_SCHEMA`].
    pub schema: String,
    /// Language binding (`rust`, `python`, `cpp`, …).
    pub language: String,
    /// Closed novel-plan catalog name (see decoder `ast_splice` module).
    pub plan: String,
    /// Optional claimed post-materialize structural hash (hex). Mismatch is
    /// repairable by recomputing within [`MAX_SPLICE_REPAIR`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_h_struct: Option<String>,
    /// 0-based repair attempt id (attempt budget, not “more intelligence”).
    #[serde(default)]
    pub repair_attempt: u8,
    /// Anchor names that must survive (excising them ⇒ SMT Deny).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preserve_anchors: Vec<String>,
    /// CST kind markers only (STREAM-style ops); never freeform source text.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cst_kinds: Vec<String>,
    /// Suite/stress: force ENGINE-403 NP-hard timeout ⇒ Deny.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub force_smt_timeout: bool,
}

impl AstSpliceIr {
    pub fn new(language: impl Into<String>, plan: impl Into<String>) -> Self {
        Self {
            schema: AST_SPLICE_SCHEMA.into(),
            language: language.into(),
            plan: plan.into(),
            expected_h_struct: None,
            repair_attempt: 0,
            preserve_anchors: Vec::new(),
            cst_kinds: Vec::new(),
            force_smt_timeout: false,
        }
    }
}

/// Structural surgery intent emitted by the neuro-symbolic engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SurgeryIntent {
    pub target_hash: NodeHash,
    pub operation: SurgeryOp,
    pub rationale: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurgeryOp {
    Excise,
    Inject {
        replacement_kind: String,
    },
    Replace {
        replacement_kind: String,
    },
    /// AGENT-3706 novel splice rail — IR→CST→\(H_{\mathrm{struct}}\) RT→SMT→splice.
    AstSpliceV1 {
        ir: AstSpliceIr,
    },
}

impl SurgeryOp {
    /// Template / splice kind tag when applicable (`None` for Excise).
    pub fn kind_tag(&self) -> Option<&str> {
        match self {
            Self::Excise => None,
            Self::Inject { replacement_kind } | Self::Replace { replacement_kind } => {
                Some(replacement_kind.as_str())
            }
            Self::AstSpliceV1 { .. } => Some(AST_SPLICE_KIND),
        }
    }

    pub fn is_ast_splice_v1(&self) -> bool {
        matches!(self, Self::AstSpliceV1 { .. })
    }
}

/// Process exit codes defined by CLI-1101.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitCode {
    Success = 0,
    SurgeryError = 1,
    SmtValidationFailure = 2,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_from_path_detects_common_extensions() {
        assert_eq!(Language::from_path("main.py"), Language::Python);
        assert_eq!(Language::from_path("lib.rs"), Language::Rust);
        assert_eq!(Language::from_path("mod.cpp"), Language::Cpp);
        assert_eq!(Language::from_path("main.go"), Language::Go);
        assert_eq!(Language::from_path("App.java"), Language::Java);
        assert_eq!(Language::from_path("Main.kt"), Language::Kotlin);
        assert_eq!(Language::from_path("build.gradle.kts"), Language::Kotlin);
        assert_eq!(Language::from_path("pom.xml"), Language::Xml);
        assert_eq!(Language::from_path("schema.sql"), Language::Sql);
        assert_eq!(Language::from_path("index.html"), Language::Html);
        assert_eq!(Language::from_path("legacy.htm"), Language::Html);
        assert_eq!(Language::from_path("app.css"), Language::Css);
        assert_eq!(Language::from_path("package.json"), Language::Json);
        assert_eq!(Language::from_path("site.webmanifest"), Language::Json);
        assert_eq!(Language::from_path("compose.yaml"), Language::Yaml);
        assert_eq!(Language::from_path("ci.yml"), Language::Yaml);
        assert_eq!(Language::from_path("index.php"), Language::Php);
        assert_eq!(Language::from_path("form.phtml"), Language::Php);
        assert_eq!(Language::from_path("app.rb"), Language::Ruby);
        assert_eq!(Language::from_path("Home.cs"), Language::Csharp);
        assert_eq!(Language::from_path("router.ex"), Language::Elixir);
        assert_eq!(Language::from_path("mix.exs"), Language::Elixir);
        assert_eq!(Language::from_path("Api.scala"), Language::Scala);
        assert_eq!(Language::from_path("access.lua"), Language::Lua);
        assert_eq!(Language::from_path("deploy.sh"), Language::Bash);
        assert_eq!(Language::from_path("Cargo.toml"), Language::Toml);
        assert_eq!(Language::from_path("README.md"), Language::Markdown);
        assert_eq!(Language::from_path("api.proto"), Language::Protobuf);
        assert_eq!(Language::from_path("Widget.svelte"), Language::Svelte);
        assert_eq!(
            Language::from_path("show.html.erb"),
            Language::EmbeddedTemplate
        );
        assert_eq!(Language::from_path("page.ejs"), Language::EmbeddedTemplate);
        assert_eq!(Language::from_path("Makefile"), Language::Make);
        assert_eq!(Language::from_path("rules.mk"), Language::Make);
        assert_eq!(Language::from_path("app.properties"), Language::Properties);
        assert_eq!(Language::from_path("build.gradle"), Language::Groovy);
        assert_eq!(Language::from_path("php.ini"), Language::Ini);
        assert_eq!(Language::from_path("Main.hs"), Language::Haskell);
        assert_eq!(Language::from_path("README"), Language::Unknown);
    }

    #[test]
    fn language_from_path_separates_typescript_from_tsx() {
        assert_eq!(Language::from_path("service.ts"), Language::Typescript);
        assert_eq!(Language::from_path("loader.mts"), Language::Typescript);
        assert_eq!(Language::from_path("legacy.cts"), Language::Typescript);
        assert_eq!(Language::from_path("Widget.tsx"), Language::Tsx);
        // `.tsx` is a distinct grammar, so it must never fold into Typescript.
        assert_ne!(Language::from_path("Widget.tsx"), Language::Typescript);
        // Neighbouring JavaScript extensions keep their own grammar.
        assert_eq!(Language::from_path("bundle.js"), Language::Javascript);
        assert_eq!(Language::as_str(Language::Typescript), "typescript");
        assert_eq!(Language::as_str(Language::Tsx), "tsx");
    }

    #[test]
    fn node_hash_is_stable() {
        let a = NodeHash::from_bytes(b"function_definition");
        let b = NodeHash::from_bytes(b"function_definition");
        assert_eq!(a, b);
        assert_eq!(a.as_str().len(), 64);
    }
}
