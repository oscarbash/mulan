//! Names of the Rust items made from Mulan keys and parameters.

use compact_str::{CompactString, format_compact};
use mitsein::compact_string1::CompactString1;
use mulan_config::Case;
use mulan_parser::Identifier;

/// The module name that represents a namespace (e.g., `user_settings`).
pub fn module(name: &Identifier) -> CompactString1 {
    name.to_compact_string1(Case::Snake)
}

/// The struct name that represents a message (e.g., `UserSettings`).
pub fn structure(name: &Identifier) -> CompactString1 {
    name.to_compact_string1(Case::Pascal)
}

/// The field name that represents a message parameter (e.g., `user_name`).
pub fn field(name: &Identifier) -> CompactString1 {
    name.to_compact_string1(Case::Snake)
}

/// The lifetime name for a `&str` field (e.g., `'user_name`).
pub fn lifetime(name: &Identifier) -> CompactString {
    format_compact!("'{}", name.to_compact_string1(Case::Snake))
}

/// The `format!` argument name that holds a variable's value
/// (e.g., `p_user_name`).
///
/// The prefix keeps it from colliding with markup bindings (`m0`, `m1`, ...).
pub fn format_arg(name: &Identifier) -> CompactString {
    format_compact!("p_{}", name.to_compact_string1(Case::Snake))
}

/// The generic type name that represents a markup parameter (e.g., `BoldFn`).
///
/// The suffix is for the docs: `bold: BoldFn` reads as a function.
pub fn markup_type(name: &Identifier) -> CompactString {
    format_compact!("{}Fn", name.to_compact_string1(Case::Pascal))
}

/// Whether `name` is a Rust (2024) keyword.
pub fn is_keyword(name: &str) -> bool {
    matches!(
        name,
        // Strict keywords.
        "as" | "async" | "await" | "break" | "const" | "continue" | "crate" | "dyn" | "else"
            | "enum" | "extern" | "false" | "fn" | "for" | "if" | "impl" | "in" | "let" | "loop"
            | "match" | "mod" | "move" | "mut" | "pub" | "ref" | "return" | "self" | "Self"
            | "static" | "struct" | "super" | "trait" | "true" | "type" | "unsafe" | "use" | "where"
            | "while"
            // Reserved keywords.
            | "abstract" | "become" | "box" | "do" | "final" | "gen" | "macro" | "override" | "priv"
            | "try" | "typeof" | "unsized" | "virtual" | "yield",
    )
}
