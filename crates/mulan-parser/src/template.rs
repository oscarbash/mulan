//! See [`Template`].

use std::sync::LazyLock;

use aho_corasick::AhoCorasick;
use compact_str::CompactString;
use mitsein::compact_string1::CompactString1;
use strum::EnumTryAs;

use crate::identifier::Identifier;

/// A message template that consists of raw text and variable placeholders.
/// For example:
///
/// ```txt
/// Hello, {name}!
/// ```
///
/// This template can later be converted to different syntaxes.
/// For example (JavaScript):
///
/// ```js
/// `Hello, ${name}!`
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    parts: Vec<TemplatePart>,
}

impl Template {
    /// Returns what this message (approximately) looks like in the locale file.
    ///
    /// E.g., it can literally return a string such as `"Hello, {name}!"`.
    /// Or `None`, if the template is empty.
    #[must_use]
    pub(super) fn preview(&self, config: &mulan_config::Config) -> Option<CompactString1> {
        static AC: LazyLock<AhoCorasick> = LazyLock::new(|| {
            AhoCorasick::new(["{", "}"]).expect("valid aho-corasick patterns and config")
        });
        let mut buffer = CompactString::default();
        for part in self.iter() {
            use crate::TemplatePart as Tp;
            match part {
                Tp::Text(text) => buffer.push_str(&AC.replace_all(text, &["{{", "}}"])),
                Tp::Placeholder(Placeholder::Variable(name)) => {
                    buffer.push_str(&name.variable_preview(config));
                }
            }
        }
        buffer.try_into().ok()
    }

    /// An iterator over all parts in the order they appear in the message.
    pub fn iter(&self) -> impl Iterator<Item = &TemplatePart> {
        self.parts.iter()
    }

    /// An iterator over [`TemplatePart::Placeholder`]/[`Placeholder::Variable`]
    /// parts in the order they appear in the message (so duplicates can be
    /// present).
    pub fn variable_iter(&self) -> impl Iterator<Item = &Identifier> {
        self.parts
            .iter()
            .filter_map(TemplatePart::try_as_placeholder_ref)
            .filter_map(Placeholder::try_as_variable_ref)
    }

    /// Returns a plain text string without dynamic placeholders
    /// if this template can presented as such.
    #[must_use]
    pub fn try_as_plain_text(&self) -> Option<&str> {
        match self.parts.as_slice() {
            [] => Some(<&str>::default()),
            [TemplatePart::Text(text)] => Some(text),
            _ => None,
        }
    }

    /// How many consecutive backticks (`` ` ``) this template contains.
    ///
    /// Needed for [`crate::Translations::markdown_preview`].
    /// If the result is more than 3, you can't simply wrap this template
    /// in a code block with three backticks.
    #[must_use]
    pub(super) fn max_consecutive_backticks(&self) -> usize {
        let mut count = 0;
        self.parts
            .iter()
            .filter_map(TemplatePart::try_as_text_ref)
            .for_each(|text| {
                let mut current_count = 0;
                for c in text.chars() {
                    if c == '`' {
                        current_count += 1;
                    } else {
                        count = count.max(current_count);
                        current_count = 0;
                    }
                }
                count = count.max(current_count);
            });
        count
    }
}

/// A part of a [`Template`].
#[derive(Debug, Clone, PartialEq, Eq, EnumTryAs)]
pub enum TemplatePart {
    /// Plain text to be used verbatim.
    Text(CompactString),

    /// See [`Placeholder`].
    Placeholder(Placeholder),
}

/// A dynamic part of a [`Template`] enclosed in `{` `}` (e.g., a variable).
#[derive(Debug, Clone, PartialEq, Eq, EnumTryAs)]
pub enum Placeholder {
    /// A stand-in for a variable (`{foo}`).
    Variable(Identifier),
}

/// Defines parsers with [`mod@chumsky`].
mod parser {
    use chumsky::prelude::*;

    use super::{Placeholder, Template, TemplatePart};
    use crate::chumsky_parse::ChumskyParser;
    use crate::identifier::Identifier;

    impl Template {
        /// Parses `Hello, {name}!` to `["Hello, ", #name, "!"]`.
        #[must_use]
        pub fn chumsky_parser<'src>(
            part_parser: &impl ChumskyParser<'src, TemplatePart>,
        ) -> impl ChumskyParser<'src, Self> {
            part_parser.repeated().collect().map(|parts| Self { parts })
        }
    }

    impl TemplatePart {
        /// Differentiates between different template part types.
        #[must_use]
        pub fn chumsky_parser<'src>(
            placeholder_parser: &impl ChumskyParser<'src, Placeholder>,
        ) -> impl ChumskyParser<'src, Self> {
            let text = {
                choice((just("{{").to('{'), just("}}").to('}'), none_of("{}")))
                    .repeated()
                    .at_least(1)
                    .collect()
                    .map(Self::Text)
            };
            let placeholder = placeholder_parser.map(Self::Placeholder);
            choice((text, placeholder))
        }
    }

    impl Placeholder {
        /// Extracts `x` from `{x}` and dfferentiates between different
        /// placeholder types.
        #[must_use]
        pub fn chumsky_parser<'src>(
            ident_parser: &impl ChumskyParser<'src, Identifier>,
        ) -> impl ChumskyParser<'src, Self> {
            ident_parser
                .padded()
                .delimited_by(just('{'), just('}'))
                .map(Self::Variable)
        }
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use self::PseudoTemplatePart::{Txt, Var};
    use super::*;
    use crate::chumsky_parse::ChumskyParser as _;
    use crate::identifier::Word;

    enum PseudoTemplatePart {
        Txt(&'static str),
        Var(&'static str),
    }

    #[rstest]
    #[case("", Some([].as_slice()))]
    #[case("  ", Some([Txt("  ")].as_slice()))]
    #[case("a\nb", Some([Txt("a\nb")].as_slice()))]
    #[case("Hey{{", Some([Txt("Hey{")].as_slice()))]
    #[case("Hey}}", Some([Txt("Hey}")].as_slice()))]
    #[case("Hello, {name}!", Some([Txt("Hello, "), Var("name"), Txt("!")].as_slice()))]
    #[case(
        "I have {n} apples! {n}!",
        Some([Txt("I have "), Var("n"), Txt(" apples! "), Var("n"), Txt("!")].as_slice()))
    ]
    #[case("{{lorem-ipsum}}", Some([Txt("{lorem-ipsum}")].as_slice()))]
    #[case("{{{lorem-ipsum}}}", Some([Txt("{"), Var("lorem-ipsum"), Txt("}")].as_slice()))]
    #[case("{{{ lorem-ipsum  }}}", Some([Txt("{"), Var("lorem-ipsum"), Txt("}")].as_slice()))]
    #[case("{{{{lorem-ipsum}}}}", Some([Txt("{{lorem-ipsum}}")].as_slice()))]
    #[case("{{{{  lorem-ipsum   }}}}", Some([Txt("{{  lorem-ipsum   }}")].as_slice()))]
    #[case("{{{{{lorem-ipsum}}}}}", Some([Txt("{{"), Var("lorem-ipsum"), Txt("}}")].as_slice()))]
    #[case(
        "aaa{bbb}ccc{{ddd}}eee{{{  fff  }}}ggg{{{{hhh}}}}iii",
        Some(
            [
                Txt("aaa"),
                Var("bbb"),
                Txt("ccc{ddd}eee{"),
                Var("fff"),
                Txt("}ggg{{hhh}}iii")
            ]
            .as_slice(),
        ),
    )]
    #[case("{}", None)]
    #[case("{lorem_ipsum}", None)]
    #[case("{", None)]
    #[case("}", None)]
    #[case("he}y", None)]
    #[case("he{y", None)]
    #[case("{a", None)]
    #[case("a}", None)]
    #[case("{six seven}", None)]
    fn parse(#[case] input: &str, #[case] expected_output: Option<&[PseudoTemplatePart]>) {
        let word_parser = Word::chumsky_parser();
        let ident_parser = Identifier::chumsky_parser(&word_parser);
        let placeholder_parser = Placeholder::chumsky_parser(&ident_parser);
        let msg_part_parser = TemplatePart::chumsky_parser(&placeholder_parser);
        let msg_parser = Template::chumsky_parser(&msg_part_parser);
        let actual_output = msg_parser.mulan_parse(input).ok();
        let expected_output = expected_output.map(|raw_parts| Template {
            parts: {
                raw_parts
                    .iter()
                    .map(|part| match part {
                        Txt(it) => TemplatePart::Text(CompactString::new(it)),
                        Var(it) => TemplatePart::Placeholder(Placeholder::Variable(
                            ident_parser.mulan_parse(it).unwrap(),
                        )),
                    })
                    .collect()
            },
        });
        assert_eq!(actual_output, expected_output);
    }
}
