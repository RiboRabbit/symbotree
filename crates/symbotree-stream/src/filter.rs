//! Syntactic-sugar filters for STREAM-301.
//!
//! Tree-sitter grammars emit unnamed punctuation and keyword tokens
//! (`{`, `}`, `;`, `if`, `return`, …) alongside the named structural nodes
//! (`if_statement`, `return_statement`). The LLM stream only needs the
//! latter; the former is pure syntax-generation noise.

use symbotree_core::is_formatting_only_kind;

/// True for Tree-sitter kinds that are raw punctuation / delimiter tokens.
pub fn is_punctuation_kind(kind: &str) -> bool {
    if kind.is_empty() {
        return false;
    }
    // Single-character operators and delimiters.
    if kind.len() == 1 {
        let ch = kind.chars().next().unwrap();
        return ch.is_ascii_punctuation() || ch.is_ascii_whitespace();
    }
    // Multi-character punctuation / delimiters common across grammars.
    matches!(
        kind,
        "::" | "->"
            | "=>"
            | "..."
            | ".."
            | "<<="
            | ">>="
            | "<<"
            | ">>"
            | "+="
            | "-="
            | "*="
            | "/="
            | "%="
            | "&="
            | "|="
            | "^="
            | "=="
            | "!="
            | "<="
            | ">="
            | "&&"
            | "||"
            | "++"
            | "--"
            | "//"
            | "/*"
            | "*/"
            | "{{"
            | "}}"
            | "${"
    )
}

/// Unnamed keyword tokens already represented by a named parent
/// (`if` under `if_statement`, `def` under `function_definition`, …).
fn is_redundant_keyword_token(kind: &str) -> bool {
    matches!(
        kind,
        "if" | "else"
            | "elif"
            | "for"
            | "while"
            | "do"
            | "switch"
            | "case"
            | "default"
            | "break"
            | "continue"
            | "return"
            | "goto"
            | "try"
            | "catch"
            | "finally"
            | "throw"
            | "raise"
            | "except"
            | "with"
            | "async"
            | "await"
            | "yield"
            | "def"
            | "class"
            | "struct"
            | "enum"
            | "union"
            | "fn"
            | "func"
            | "function"
            | "let"
            | "const"
            | "var"
            | "mut"
            | "pub"
            | "private"
            | "protected"
            | "public"
            | "static"
            | "virtual"
            | "override"
            | "inline"
            | "typedef"
            | "typename"
            | "template"
            | "namespace"
            | "using"
            | "import"
            | "from"
            | "as"
            | "in"
            | "of"
            | "new"
            | "delete"
            | "sizeof"
            | "typeof"
            | "match"
            | "when"
            | "where"
            | "select"
            | "true"
            | "false"
            | "null"
            | "nil"
            | "None"
            | "True"
            | "False"
            | "pass"
            | "and"
            | "or"
            | "not"
            | "is"
            | "lambda"
            | "package"
            | "module"
            | "export"
            | "type"
            | "interface"
            | "implements"
            | "extends"
            | "super"
            | "this"
            | "self"
            | "crate"
            | "use"
            | "mod"
            | "impl"
            | "trait"
            | "unsafe"
            | "extern"
            | "include"
            | "ifdef"
            | "ifndef"
            | "endif"
            | "pragma"
            | "define"
    )
}

/// String / template delimiter fragments that echo syntax rather than intent.
fn is_string_delimiter_kind(kind: &str) -> bool {
    matches!(
        kind,
        "string_start"
            | "string_end"
            | "string_content"
            | "escape_sequence"
            | "interpolation"
            | "raw_string_literal"
            | "\""
            | "'"
            | "`"
            | "r\""
            | "b\""
            | "f\""
    ) || kind.starts_with("string_") && kind != "string"
}

/// Expression-level wrappers that add nesting without structural intent.
fn is_noise_wrapper_kind(kind: &str) -> bool {
    matches!(
        kind,
        "expression_statement"
            | "parenthesized_expression"
            | "expression_list"
            | "concatenated_string"
            | "dotted_name"
            | "attribute"
            | "subscript"
            | "slice"
            | "keyword_argument"
            | "list_splat_pattern"
            | "dictionary_splat_pattern"
            | "pair"
            | "list"
            | "tuple"
            | "dictionary"
            | "set"
            | "list_comprehension"
            | "dictionary_comprehension"
            | "set_comprehension"
            | "generator_expression"
            | "conditional_expression"
            | "await"
            | "named_expression"
            | "as_pattern"
            | "binary_expression"
            | "unary_expression"
            | "update_expression"
            | "assignment_expression"
            | "augmented_assignment"
            | "assignment"
            | "pattern_list"
            | "comparison_operator"
            | "boolean_operator"
            | "not_operator"
            | "cast_expression"
            | "sizeof_expression"
            | "pointer_expression"
            | "field_expression"
            | "subscript_expression"
            | "new_expression"
            | "delete_expression"
            | "comma_expression"
            | "initializer_list"
            | "init_declarator"
            | "condition_clause"
            | "else_clause"
            | "argument_list"
            | "parameter_list"
            | "parameters"
            | "formal_parameters"
            | "lambda_parameters"
            | "function_declarator"
            | "pointer_declarator"
            | "reference_declarator"
            | "abstract_pointer_declarator"
            | "type_arguments"
            | "type_parameters"
            | "template_argument_list"
            | "template_parameter_list"
            | "field_declaration_list"
            | "declaration_list"
            | "statement_block"
            | "statement_list"
    )
}

/// Returns true when a node should be omitted from the symbol stream.
///
/// Omitted nodes' children are still visited — only the node itself is
/// skipped — so nested structure is preserved.
pub fn is_syntactic_sugar(kind: &str, named: bool) -> bool {
    if is_formatting_only_kind(kind) {
        return true;
    }
    if is_punctuation_kind(kind) {
        return true;
    }
    if is_string_delimiter_kind(kind) {
        return true;
    }
    if !named && is_redundant_keyword_token(kind) {
        return true;
    }
    // Unnamed leftovers that are not structural markers.
    if !named {
        return true;
    }
    if is_noise_wrapper_kind(kind) {
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn punctuation_and_keywords_are_sugar() {
        assert!(is_syntactic_sugar("{", false));
        assert!(is_syntactic_sugar(";", false));
        assert!(is_syntactic_sugar("if", false));
        assert!(is_syntactic_sugar("return", false));
        assert!(is_syntactic_sugar("def", false));
        assert!(is_syntactic_sugar("comment", true));
        assert!(is_syntactic_sugar("string_start", true));
        assert!(is_syntactic_sugar("expression_statement", true));
    }

    #[test]
    fn structural_kinds_are_kept() {
        assert!(!is_syntactic_sugar("function_definition", true));
        assert!(!is_syntactic_sugar("if_statement", true));
        assert!(!is_syntactic_sugar("return_statement", true));
        assert!(!is_syntactic_sugar("call_expression", true));
        assert!(!is_syntactic_sugar("identifier", true));
    }
}
