//! See [`RawTemplate`] and [`Template`].

use std::iter;
use std::sync::LazyLock;

use aho_corasick::AhoCorasick;
use compact_str::{CompactString, format_compact};
use mitsein::compact_string1::CompactString1;
use strum::EnumTryAs;

use crate::identifier::Identifier;

/// A parsed message whose meaning isn't checked yet.
///
/// E.g., `{b} and {#b}x{/b}` is a valid [`RawTemplate`],
/// even though `b` is both a variable and markup.
///
/// Checked counterpart: [`Template`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawTemplate {
    parts: Vec<RawTemplatePart>,
}

impl RawTemplate {
    /// An iterator over all parts, including the ones nested in markup,
    /// in the order they appear in the message.
    ///
    /// A markup part comes before its children.
    fn deep_iter(&self) -> Box<dyn Iterator<Item = &RawTemplatePart> + '_> {
        Box::new(self.parts.iter().flat_map(|part| {
            let children = {
                part.try_as_placeholder_ref()
                    .and_then(RawPlaceholder::try_as_markup_ref)
                    .map(|markup| markup.children.deep_iter())
            };
            iter::once(part).chain(children.into_iter().flatten())
        }))
    }

    /// An iterator over all placeholders, including the ones nested
    /// in markup, in the order they appear in the message.
    pub(super) fn placeholders(&self) -> impl Iterator<Item = &RawPlaceholder> {
        self.deep_iter()
            .filter_map(RawTemplatePart::try_as_placeholder_ref)
    }
}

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
    /// Converts a [`RawTemplate`] without checking it.
    /// The checks are in [`crate::schemas::locale_map::LMessage::new`].
    pub(super) fn from_raw(raw: RawTemplate) -> Self {
        use self::{RawPlaceholder as Ph, RawTemplatePart as Tp};
        let parts = {
            raw.parts
                .into_iter()
                .map(|part| match part {
                    Tp::Text(text) => TemplatePart::Text(text),
                    Tp::Placeholder(Ph::Variable(name)) => {
                        TemplatePart::Placeholder(Placeholder::Variable(name))
                    }
                    Tp::Placeholder(Ph::Markup(markup)) => {
                        TemplatePart::Placeholder(Placeholder::Markup(Markup {
                            name: markup.name,
                            children: Self::from_raw(markup.children),
                        }))
                    }
                })
                .collect()
        };
        Self { parts }
    }

    /// Returns what this message (approximately) looks like in the locale file.
    ///
    /// E.g., it can literally return a string such as `"Hello, {name}!"`.
    /// Or `None`, if the template is empty.
    #[must_use]
    pub(super) fn preview(&self, config: &mulan_config::Config) -> Option<CompactString1> {
        let mut buffer = CompactString::default();
        self.write_preview(config, &mut buffer);
        buffer.try_into().ok()
    }

    /// Appends [`Self::preview`] to `buffer`.
    fn write_preview(&self, config: &mulan_config::Config, buffer: &mut CompactString) {
        static AC: LazyLock<AhoCorasick> = LazyLock::new(|| {
            AhoCorasick::new(["{", "}"]).expect("valid aho-corasick patterns and config")
        });
        for part in self.iter() {
            use crate::{Placeholder as Ph, TemplatePart as Tp};
            match part {
                Tp::Text(text) => buffer.push_str(&AC.replace_all(text, &["{{", "}}"])),
                Tp::Placeholder(Ph::Variable(name)) => {
                    buffer.push_str(&name.variable_preview(config));
                }
                Tp::Placeholder(Ph::Markup(markup)) => {
                    let name = markup.name.to_compact_string1(config.key_case);
                    buffer.push_str(&format_compact!("{{#{name}}}"));
                    markup.children.write_preview(config, buffer);
                    buffer.push_str(&format_compact!("{{/{name}}}"));
                }
            }
        }
    }

    /// An iterator over all parts in the order they appear in the message.
    pub fn iter(&self) -> impl Iterator<Item = &TemplatePart> {
        self.parts.iter()
    }

    /// An iterator over all parts, including the ones nested in markup,
    /// in the order they appear in the message.
    ///
    /// A markup part comes before its children.
    fn deep_iter(&self) -> Box<dyn Iterator<Item = &TemplatePart> + '_> {
        Box::new(self.parts.iter().flat_map(|part| {
            let children = {
                part.try_as_placeholder_ref()
                    .and_then(Placeholder::try_as_markup_ref)
                    .map(|markup| markup.children.deep_iter())
            };
            iter::once(part).chain(children.into_iter().flatten())
        }))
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
        self.deep_iter()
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

/// A part of a [`RawTemplate`].
#[derive(Debug, Clone, PartialEq, Eq, EnumTryAs)]
pub enum RawTemplatePart {
    /// Plain text. `{{` and `}}` are already replaced with `{` and `}`.
    Text(CompactString),

    /// See [`RawPlaceholder`].
    Placeholder(RawPlaceholder),
}

/// A part of a [`Template`].
#[derive(Debug, Clone, PartialEq, Eq, EnumTryAs)]
pub enum TemplatePart {
    /// Plain text to be used verbatim.
    Text(CompactString),

    /// See [`Placeholder`].
    Placeholder(Placeholder),
}

/// Checked counterpart: [`Placeholder`].
#[derive(Debug, Clone, PartialEq, Eq, EnumTryAs)]
pub enum RawPlaceholder {
    /// A stand-in for a variable (`{foo}`).
    Variable(Identifier),

    /// See [`RawMarkup`].
    Markup(RawMarkup),
}

/// A dynamic part of a [`Template`] enclosed in `{` `}` (e.g., a variable).
#[derive(Debug, Clone, PartialEq, Eq, EnumTryAs)]
pub enum Placeholder {
    /// A stand-in for a variable (`{foo}`).
    Variable(Identifier),

    /// See [`Markup`].
    Markup(Markup),
}

/// Checked counterpart: [`Markup`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawMarkup {
    pub name: Identifier,

    /// Everything between the opening and the closing tags.
    pub children: RawTemplate,
}

/// A placeholder like `{#b}Hello{/b}`.
/// The caller passes a function `b`, and it gets the rendered children.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Markup {
    pub name: Identifier,

    /// Everything between the opening and the closing tags.
    /// Can contain other placeholders, including markup.
    pub children: Template,
}

/// Defines parsers with [`mod@chumsky`].
mod parser {
    use chumsky::prelude::*;

    use super::{RawMarkup, RawPlaceholder, RawTemplate, RawTemplatePart};
    use crate::chumsky_parse::ChumskyParser;
    use crate::identifier::Identifier;

    impl RawTemplate {
        /// Parses `Hello, {name}!` to `["Hello, ", #name, "!"]`.
        #[must_use]
        pub fn chumsky_parser<'src: 'ident_parser, 'ident_parser>(
            ident_parser: &'ident_parser impl ChumskyParser<'src, Identifier>,
        ) -> impl ChumskyParser<'src, Self> {
            type TemplateRecursive<'src, 'ident_parser> = Recursive<
                chumsky::recursive::Direct<
                    'src,
                    'ident_parser,
                    &'src str,
                    RawTemplate,
                    extra::Err<Rich<'src, char>>,
                >,
            >;
            recursive(|template_parser: TemplateRecursive<'src, 'ident_parser>| {
                let placeholder_parser =
                    RawPlaceholder::chumsky_parser(ident_parser, template_parser);
                RawTemplatePart::chumsky_parser(placeholder_parser)
                    .repeated()
                    .collect()
                    .map(|parts| Self { parts })
            })
        }
    }

    impl RawTemplatePart {
        /// Parses plain text or a placeholder.
        #[must_use]
        pub fn chumsky_parser<'src>(
            placeholder_parser: impl ChumskyParser<'src, RawPlaceholder> + Clone,
        ) -> impl ChumskyParser<'src, Self> + Clone {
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

    impl RawPlaceholder {
        /// Parses `{x}` or `{#x}...{/x}`.
        ///
        /// `template_parser` parses the markup children.
        #[must_use]
        pub fn chumsky_parser<'src>(
            ident_parser: &impl ChumskyParser<'src, Identifier>,
            template_parser: impl ChumskyParser<'src, RawTemplate> + Clone,
        ) -> impl ChumskyParser<'src, Self> + Clone {
            let variable = {
                ident_parser
                    .padded()
                    .delimited_by(just('{'), just('}'))
                    .map(Self::Variable)
            };
            // `{#x}` if `sigil` is `#`, `{/x}` if `sigil` is `/`.
            let markup_tag = |sigil| {
                just(sigil)
                    .padded()
                    .ignore_then(ident_parser)
                    .padded()
                    .delimited_by(just('{'), just('}'))
            };
            let markup = {
                markup_tag('#')
                    .then(template_parser)
                    .then(markup_tag('/').map_with(|name, e| (name, e.span())))
                    .validate(
                        |((name, children), (closing_name, closing_span)), _, emitter| {
                            if name != closing_name {
                                let message = "this closing tag doesn't match the opening one";
                                emitter.emit(Rich::custom(closing_span, message));
                            }
                            Self::Markup(RawMarkup { name, children })
                        },
                    )
            };
            choice((variable, markup))
        }
    }
}

#[cfg(test)]
#[expect(clippy::single_range_in_vec_init, reason = "lists of spans")]
mod tests {
    use mulan_config::Config;
    use rstest::rstest;

    use self::PseudoTemplatePart::{Mkp, Txt, Var};
    use super::*;
    use crate::chumsky_parse::ChumskyParser as _;
    use crate::identifier::Word;

    enum PseudoTemplatePart {
        Txt(&'static str),
        Var(&'static str),
        Mkp(&'static str, &'static [Self]),
    }

    fn identifier(raw: &str) -> Identifier {
        let word_parser = Word::chumsky_parser();
        let ident_parser = Identifier::chumsky_parser(&word_parser);
        ident_parser.mulan_parse(raw).unwrap()
    }

    fn template(raw: &str) -> Template {
        let word_parser = Word::chumsky_parser();
        let ident_parser = Identifier::chumsky_parser(&word_parser);
        let raw_template = {
            RawTemplate::chumsky_parser(&ident_parser)
                .mulan_parse(raw)
                .unwrap()
        };
        Template::from_raw(raw_template)
    }

    fn pseudo_template(raw_parts: &[PseudoTemplatePart]) -> RawTemplate {
        let parts = {
            raw_parts
                .iter()
                .map(|part| match part {
                    Txt(it) => RawTemplatePart::Text(CompactString::new(it)),
                    Var(it) => {
                        RawTemplatePart::Placeholder(RawPlaceholder::Variable(identifier(it)))
                    }
                    Mkp(name, children) => {
                        RawTemplatePart::Placeholder(RawPlaceholder::Markup(RawMarkup {
                            name: identifier(name),
                            children: pseudo_template(children),
                        }))
                    }
                })
                .collect()
        };
        RawTemplate { parts }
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
    #[case(
        "It was {#description}cool{/description}!",
        Some([Txt("It was "), Mkp("description", &[Txt("cool")]), Txt("!")].as_slice()),
    )]
    #[case("{#a}{/a}", Some([Mkp("a", &[])].as_slice()))]
    #[case("{ #a }{ /a }", Some([Mkp("a", &[])].as_slice()))]
    #[case("{# a }{/ a }", Some([Mkp("a", &[])].as_slice()))]
    #[case("{ # a\n}{ / a }", Some([Mkp("a", &[])].as_slice()))]
    #[case("{#a}{{x}}{/a}", Some([Mkp("a", &[Txt("{x}")])].as_slice()))]
    #[case("{#a}Hi, {name}!{/a}", Some([Mkp("a", &[Txt("Hi, "), Var("name"), Txt("!")])].as_slice()))]
    #[case("{#b}{#b}x{/b}{/b}", Some([Mkp("b", &[Mkp("b", &[Txt("x")])])].as_slice()))]
    #[case(
        "I am very {#b}big{/b} and {#b}strong{/b}!",
        Some(
            [
                Txt("I am very "),
                Mkp("b", &[Txt("big")]),
                Txt(" and "),
                Mkp("b", &[Txt("strong")]),
                Txt("!"),
            ]
            .as_slice(),
        ),
    )]
    #[case(
        "{#n7}{#n2}{#n1}{/n1}{/n2}{#n5}{#n4}{#n3}{/n3}{/n4}{/n5}{#n6}{/n6}{/n7}{#n8}{/n8}",
        Some(
            [
                Mkp(
                    "n7",
                    &[
                        Mkp("n2", &[Mkp("n1", &[])]),
                        Mkp("n5", &[Mkp("n4", &[Mkp("n3", &[])])]),
                        Mkp("n6", &[]),
                    ],
                ),
                Mkp("n8", &[]),
            ]
            .as_slice(),
        ),
    )]
    #[case("{#a}", None)]
    #[case("{/a}", None)]
    #[case("{#a}x", None)]
    #[case("x{/a}", None)]
    #[case("{#a}{/b}", None)]
    #[case("{#a}{#b}{/a}{/b}", None)]
    #[case("{#a}{#b}{/b}", None)]
    #[case("{#a/}", None)]
    #[case("{#}{/}", None)]
    #[case("{#a b}{/a b}", None)]
    #[case("{#A}{/A}", None)]
    #[case("{##a}{/a}", None)]
    #[case("{#a}{//a}", None)]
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
        let template_parser = RawTemplate::chumsky_parser(&ident_parser);
        let actual_output = template_parser.mulan_parse(input).ok();
        let expected_output = expected_output.map(pseudo_template);
        assert_eq!(actual_output, expected_output);
    }

    #[rstest]
    #[case("{#a}x{/b}", &[5..9])]
    #[case("{#a}{#b}{/a}{/b}", &[8..12, 12..16])]
    #[case("{#a}x{ / b }", &[5..12])]
    #[case("{#a}{#b}x{/b}{/c}", &[13..17])]
    #[case("{#a}{#b}x{/c}{/a}", &[9..13])]
    #[case("{#a}x{/a}{#b}y{/c}", &[14..18])]
    fn parse_closing_tag_errors(
        #[case] input: &str,
        #[case] expected_spans: &[std::ops::Range<usize>],
    ) {
        let word_parser = Word::chumsky_parser();
        let ident_parser = Identifier::chumsky_parser(&word_parser);
        let template_parser = RawTemplate::chumsky_parser(&ident_parser);
        let actual_output = {
            template_parser
                .mulan_parse(input)
                .unwrap_err()
                .errors
                .into_iter()
                .map(|error| (error.message, error.span.into()))
                .collect::<Vec<_>>()
        };
        let expected_output = {
            expected_spans
                .iter()
                .map(|span| {
                    let message = "this closing tag doesn't match the opening one".to_owned();
                    (message, span.clone())
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(actual_output, expected_output);
    }

    #[rstest]
    #[case("", None)]
    #[case("Hello, { name }!", Some("Hello, {name}!"))]
    #[case("{{x}}", Some("{{x}}"))]
    #[case(
        "It was { # a }c{{o}}ol, {name}{#b}{/b}{/ a }!",
        Some("It was {#a}c{{o}}ol, {name}{#b}{/b}{/a}!")
    )]
    fn preview(#[case] input: &str, #[case] expected_output: Option<&str>) {
        let actual_output = template(input).preview(&Config::dummy());
        let actual_output = actual_output.map(|it| it.to_string());
        assert_eq!(actual_output.as_deref(), expected_output);
    }

    #[rstest]
    #[case("", 0)]
    #[case("a``b`", 2)]
    #[case("`{x}``", 2)]
    #[case("``{#b}```{#c}````{/c}{/b}`", 4)]
    fn max_consecutive_backticks(#[case] input: &str, #[case] expected_output: usize) {
        assert_eq!(template(input).max_consecutive_backticks(), expected_output);
    }
}
