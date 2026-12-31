//! Generates Rust expressions that build the text of a message.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use aho_corasick::AhoCorasick;
use compact_str::{CompactString, CompactStringExt as _, ToCompactString as _, format_compact};
use indoc::formatdoc;

use crate::rust::{INDENT, name};

pub fn generate_message(template: &mulan_parser::Template, allow_str: bool) -> CompactString {
    if let Some(text) = template.try_as_plain_text() {
        return format_compact!(
            "\"{contents}\"{tail}",
            contents = text.escape_debug(),
            tail = if allow_str { "" } else { ".to_owned()" },
        );
    }
    let mut bindings = Vec::new();
    let result = generate_format_call(template, &mut bindings);
    if bindings.is_empty() {
        return result;
    }
    let block = formatdoc! {"
        {{
            {bindings}
            {result}
        }}\
        ",
        bindings = indent::indent_by(INDENT, bindings.join("\n")),
    };
    block.into()
}

/// Generates a `format!(..)` call for the parts of `template`.
///
/// Each markup call goes into a `let` binding (`m0`, `m1`...)
/// and is collected in `bindings` in evaluation order.
fn generate_format_call(
    template: &mulan_parser::Template,
    bindings: &mut Vec<CompactString>,
) -> CompactString {
    use mulan_parser::{Placeholder as Ph, TemplatePart as Tp};
    static AC: LazyLock<AhoCorasick> = LazyLock::new(|| {
        AhoCorasick::new(["{", "}"]).expect("valid aho-corasick patterns and config")
    });
    let mut contents = CompactString::default();
    let mut variables = BTreeSet::new();
    for part in template.iter() {
        match part {
            Tp::Text(text) => {
                let text = AC.replace_all(text, &["{{", "}}"]);
                contents.push_str(&text.escape_debug().to_compact_string());
            }
            Tp::Placeholder(Ph::Variable(variable)) => {
                let format_arg = self::name::format_arg(variable);
                contents.push_str(&format_compact!("{{{format_arg}}}"));
                variables.insert(variable);
            }
            Tp::Placeholder(Ph::Markup(markup)) => {
                let argument = markup.children.try_as_plain_text().map_or_else(
                    || generate_format_call(&markup.children, bindings),
                    |text| format_compact!("\"{}\".to_owned()", text.escape_debug()),
                );
                let binding = format_compact!("m{}", bindings.len());
                bindings.push(format_compact!(
                    "let {binding} = (self.{field})({argument});",
                    field = self::name::field(&markup.name),
                ));
                contents.push_str(&format_compact!("{{{binding}}}"));
            }
        }
    }
    let named_parameters = {
        variables
            .into_iter()
            .map(|variable| {
                format_compact!(
                    ", {format_arg} = self.{field}",
                    format_arg = self::name::format_arg(variable),
                    field = self::name::field(variable),
                )
            })
            .concat_compact()
    };
    format_compact!("format!(\"{contents}\"{named_parameters})")
}
