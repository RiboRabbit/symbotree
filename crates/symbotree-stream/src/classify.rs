//! Map Tree-sitter node kinds onto abstract structural intent opcodes.

use serde::{Deserialize, Serialize};

/// Abstract structural intent marker emitted into the symbol stream.
///
/// These opcodes deliberately *do not* echo source syntax: ENGINE-401 is
/// expected to reason over `Func` / `If` / `Return` rather than regenerate
/// braces and semicolons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum IntentOp {
    Module = 1,
    Func = 2,
    Param = 3,
    Block = 4,
    If = 5,
    Else = 6,
    Loop = 7,
    Return = 8,
    Call = 9,
    Decl = 10,
    Type = 11,
    Ident = 12,
    Lit = 13,
    Macro = 14,
    Class = 15,
    Match = 16,
    Try = 17,
    Throw = 18,
    /// Cross-language / ASG structural anchor (PARSER-104), when attached.
    Anchor = 19,
}

impl IntentOp {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Module => "module",
            Self::Func => "func",
            Self::Param => "param",
            Self::Block => "block",
            Self::If => "if",
            Self::Else => "else",
            Self::Loop => "loop",
            Self::Return => "return",
            Self::Call => "call",
            Self::Decl => "decl",
            Self::Type => "type",
            Self::Ident => "ident",
            Self::Lit => "lit",
            Self::Macro => "macro",
            Self::Class => "class",
            Self::Match => "match",
            Self::Try => "try",
            Self::Throw => "throw",
            Self::Anchor => "anchor",
        }
    }

    pub fn from_u8(value: u8) -> Option<Self> {
        Some(match value {
            1 => Self::Module,
            2 => Self::Func,
            3 => Self::Param,
            4 => Self::Block,
            5 => Self::If,
            6 => Self::Else,
            7 => Self::Loop,
            8 => Self::Return,
            9 => Self::Call,
            10 => Self::Decl,
            11 => Self::Type,
            12 => Self::Ident,
            13 => Self::Lit,
            14 => Self::Macro,
            15 => Self::Class,
            16 => Self::Match,
            17 => Self::Try,
            18 => Self::Throw,
            19 => Self::Anchor,
            _ => return None,
        })
    }
}

/// Classify a Tree-sitter (or `#MACRO`) kind into an intent opcode.
///
/// Returns `None` for kinds that survived the sugar filter but still carry
/// no structural intent worth emitting (keeps sequence lengths short for
/// local attention).
pub fn classify_kind(kind: &str) -> Option<IntentOp> {
    match kind {
        "translation_unit" | "module" | "source_file" | "program" | "document"
        | "compilation_unit"
        // PARSER-105: CSS / YAML roots. Do not reuse kinds already owned by
        // the existing polyglot set (e.g. XML `element`, JS `object`).
        | "stylesheet"
        | "stream"
        | "chunk"
        | "template"
        | "makefile"
        | "source"
        | "haskell" => Some(IntentOp::Module),

        "function_definition"
        | "function_item"
        | "function_declaration"
        | "method_declaration"
        | "method_definition"
        // TypeScript declares callables without bodies in interfaces, abstract
        // classes and `.d.ts` ambient blocks; those signatures *are* the API
        // surface, so they must reach the stream as functions.
        | "method_signature"
        | "function_signature"
        | "abstract_method_signature"
        | "construct_signature"
        | "constructor_declaration"
        | "destructor_declaration"
        | "arrow_function"
        | "function"
        | "function_expression"
        | "generator_function"
        | "generator_function_declaration"
        | "lambda_expression"
        | "lambda" => Some(IntentOp::Func),

        "parameter_declaration"
        | "parameter"
        | "required_parameter"
        | "optional_parameter"
        | "typed_parameter"
        | "identifier_parameter"
        | "spread_parameter"
        | "rest_parameter"
        | "simple_parameter"
        | "default_parameter"
        | "typed_default_parameter" => Some(IntentOp::Param),

        "compound_statement" | "block" | "block_statement" | "suite" => Some(IntentOp::Block),

        "if_statement" | "if_expression" => Some(IntentOp::If),

        "else_clause" | "elif_clause" | "else_if_clause" => Some(IntentOp::Else),

        "for_statement"
        | "for_expression"
        | "for_in_statement"
        | "for_range_loop"
        | "while_statement"
        | "while_expression"
        | "do_statement"
        | "loop_expression"
        | "loop_statement"
        | "for_each_statement"
        | "enhanced_for_statement" => Some(IntentOp::Loop),

        "return_statement" | "return_expression" | "yield_statement" | "yield_expression" => {
            Some(IntentOp::Return)
        }

        "call_expression" | "call" | "method_invocation" | "invoke_expression" => {
            Some(IntentOp::Call)
        }

        "declaration"
        | "lexical_declaration"
        | "variable_declaration"
        | "variable_declarator"
        | "short_var_declaration"
        | "const_item"
        | "static_item"
        | "let_declaration"
        | "let_statement"
        | "field_declaration"
        | "property_declaration"
        // TypeScript interface / type-literal members and `.d.ts` ambient
        // blocks: the declared shape a caller has to honour.
        | "property_signature"
        | "index_signature"
        | "public_field_definition"
        | "ambient_declaration"
        | "internal_module"
        | "type_alias_declaration"
        | "type_item"
        | "using_declaration"
        | "import_declaration"
        | "import_statement"
        | "import_from_statement"
        | "use_declaration"
        | "mod_item"
        | "namespace_definition"
        // PARSER-105 web markup / stylesheet / API kinds that do not collide
        // with the existing PARSER-101 / CTXPACK-1901 grammars.
        | "start_tag"
        | "self_closing_tag"
        | "pair"
        | "block_mapping_pair" => Some(IntentOp::Decl),

        "primitive_type"
        | "type_identifier"
        | "type_annotation"
        | "type"
        | "scoped_type_identifier"
        | "generic_type"
        | "template_type"
        | "sized_type_specifier"
        | "type_descriptor"
        | "array_type"
        | "reference_type"
        | "pointer_type" => Some(IntentOp::Type),

        "class_definition"
        | "class_declaration"
        | "class_specifier"
        | "struct_specifier"
        | "struct_item"
        | "struct_declaration"
        | "union_specifier"
        | "enum_specifier"
        | "enum_item"
        | "enum_declaration"
        | "interface_declaration"
        | "abstract_class_declaration"
        | "trait_item"
        | "impl_item"
        | "object_declaration"
        | "companion_object"
        | "script_element"
        | "style_element"
        | "rule_set"
        | "media_statement"
        | "keyframes_statement"
        | "block_mapping"
        | "flow_mapping" => Some(IntentOp::Class),

        "match_expression" | "match_statement" | "switch_statement" | "switch_expression"
        | "when_expression" | "case_statement" => Some(IntentOp::Match),

        "try_statement" | "try_expression" | "catch_clause" | "finally_clause"
        | "except_clause" => Some(IntentOp::Try),

        "throw_statement" | "throw_expression" | "raise_statement" => Some(IntentOp::Throw),

        "identifier"
        | "field_identifier"
        | "property_identifier"
        | "shorthand_property_identifier"
        | "name"
        | "property_identifier_pattern"
        | "tag_name"
        | "attribute_name"
        | "property_name"
        | "class_name" => Some(IntentOp::Ident),

        "number_literal"
        | "integer_literal"
        | "float_literal"
        | "string"
        | "string_literal"
        | "char_literal"
        | "character_literal"
        | "true"
        | "false"
        | "null"
        | "nil"
        | "none"
        | "boolean_literal"
        | "raw_string_literal"
        | "interpreted_string_literal"
        // PARSER-105: CSS / YAML literals. Do not classify JS/TS `number`.
        | "integer_value"
        | "float_value"
        | "color_value"
        | "plain_value"
        | "plain_scalar" => Some(IntentOp::Lit),

        "#MACRO" => Some(IntentOp::Macro),

        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_core_control_flow() {
        assert_eq!(classify_kind("function_definition"), Some(IntentOp::Func));
        assert_eq!(classify_kind("if_statement"), Some(IntentOp::If));
        assert_eq!(classify_kind("for_statement"), Some(IntentOp::Loop));
        assert_eq!(classify_kind("return_statement"), Some(IntentOp::Return));
        assert_eq!(classify_kind("call_expression"), Some(IntentOp::Call));
        assert_eq!(classify_kind("#MACRO"), Some(IntentOp::Macro));
    }

    /// CTXPACK-1901: TypeScript inherits the JavaScript kinds for free, but a
    /// TS agent that cannot see type shape cannot navigate the code, so the
    /// TS-only declaration kinds must classify too.
    #[test]
    fn classifies_typescript_declarations() {
        assert_eq!(
            classify_kind("interface_declaration"),
            Some(IntentOp::Class)
        );
        assert_eq!(
            classify_kind("abstract_class_declaration"),
            Some(IntentOp::Class)
        );
        assert_eq!(classify_kind("enum_declaration"), Some(IntentOp::Class));
        assert_eq!(
            classify_kind("type_alias_declaration"),
            Some(IntentOp::Decl)
        );
        assert_eq!(classify_kind("property_signature"), Some(IntentOp::Decl));
        assert_eq!(classify_kind("ambient_declaration"), Some(IntentOp::Decl));
        assert_eq!(classify_kind("method_signature"), Some(IntentOp::Func));
        assert_eq!(classify_kind("function_signature"), Some(IntentOp::Func));
        assert_eq!(
            classify_kind("abstract_method_signature"),
            Some(IntentOp::Func)
        );
    }

    /// PARSER-105: web markup / stylesheet / API kinds classify without
    /// stealing XML `element` or JS/TS `object` / `number`.
    #[test]
    fn classifies_web_application_kinds() {
        assert_eq!(classify_kind("stylesheet"), Some(IntentOp::Module));
        assert_eq!(classify_kind("stream"), Some(IntentOp::Module));
        assert_eq!(classify_kind("chunk"), Some(IntentOp::Module));
        assert_eq!(classify_kind("template"), Some(IntentOp::Module));
        assert_eq!(classify_kind("makefile"), Some(IntentOp::Module));
        assert_eq!(classify_kind("source"), Some(IntentOp::Module));
        assert_eq!(classify_kind("haskell"), Some(IntentOp::Module));
        assert_eq!(classify_kind("rule_set"), Some(IntentOp::Class));
        assert_eq!(classify_kind("script_element"), Some(IntentOp::Class));
        assert_eq!(classify_kind("start_tag"), Some(IntentOp::Decl));
        assert_eq!(classify_kind("pair"), Some(IntentOp::Decl));
        assert_eq!(classify_kind("tag_name"), Some(IntentOp::Ident));
        assert_eq!(classify_kind("property_name"), Some(IntentOp::Ident));
        assert_eq!(classify_kind("color_value"), Some(IntentOp::Lit));
        assert_eq!(classify_kind("plain_scalar"), Some(IntentOp::Lit));
        assert_eq!(classify_kind("element"), None);
        assert_eq!(classify_kind("object"), None);
        assert_eq!(classify_kind("number"), None);
    }
}
