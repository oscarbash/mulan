//! See [`Template`].

use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::sync::LazyLock;

use aho_corasick::AhoCorasick;
use compact_str::{CompactString, format_compact};
use mitsein::btree_set1::BTreeSet1;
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
    /// Checks the parts of a message and builds a template from them.
    ///
    /// Fails with the names that are used with different types
    /// (e.g., `b` in `{b} and {#b}x{/b}`).
    pub fn new(parts: Vec<TemplatePart>) -> Result<Self, BTreeSet1<Identifier>> {
        let template = Self { parts };
        let mut data_types = BTreeMap::new();
        let mut conflicts = BTreeSet::new();
        for (name, data_type) in template.placeholders().map(Placeholder::parameter) {
            if *data_types.entry(name).or_insert(data_type) != data_type {
                conflicts.insert(name.clone());
            }
        }
        BTreeSet1::try_from(conflicts).map_or(Ok(template), Err)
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

    /// An iterator over all placeholders, including the ones nested
    /// in markup, in the order they appear in the message.
    fn placeholders(&self) -> impl Iterator<Item = &Placeholder> {
        self.deep_iter()
            .filter_map(TemplatePart::try_as_placeholder_ref)
    }

    /// All parameters of this message with their types.
    #[must_use]
    pub fn parameters(&self) -> BTreeMap<&Identifier, ParameterType> {
        self.placeholders().map(Placeholder::parameter).collect()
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

    /// See [`Markup`].
    Markup(Markup),
}

impl Placeholder {
    /// The parameter this placeholder refers to, and its type.
    #[must_use]
    pub const fn parameter(&self) -> (&Identifier, ParameterType) {
        match self {
            Self::Variable(name) => (name, ParameterType::String),
            Self::Markup(markup) => (&markup.name, ParameterType::Markup),
        }
    }
}

/// Text wrapped in a pair of tags (`{#foo}...{/foo}`) that will be passed
/// to a function named `foo`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Markup {
    pub name: Identifier,

    /// Everything between the opening and the closing tags.
    /// Can contain other placeholders, including markup.
    pub children: Template,
}

/// What the caller has to pass for a parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterType {
    /// A string for a variable (`{foo}`).
    String,

    /// A function that markup (`{#foo}...{/foo}`) applies to its children.
    Markup,
}

impl ParameterType {
    /// The name of this type for humans (e.g., in error messages).
    ///
    /// Like type names in code, these names aren't translated.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::String => "String",
            Self::Markup => "Markup",
        }
    }
}

/// Defines parsers with [`mod@chumsky`].
mod parser {
    use chumsky::prelude::*;

    use super::{Markup, Placeholder, Template, TemplatePart};
    use crate::chumsky_parse::ChumskyParser;
    use crate::identifier::Identifier;

    impl Template {
        /// Parses `Hello, {name}!` to `["Hello, ", #name, "!"]`.
        ///
        /// Only checks the syntax. Pass the result to [`Template::new`].
        #[must_use]
        pub fn parts_chumsky_parser<'src: 'ident_parser, 'ident_parser>(
            ident_parser: &'ident_parser impl ChumskyParser<'src, Identifier>,
        ) -> impl ChumskyParser<'src, Vec<TemplatePart>> {
            type PartsRecursive<'src, 'ident_parser> = Recursive<
                chumsky::recursive::Direct<
                    'src,
                    'ident_parser,
                    &'src str,
                    Vec<TemplatePart>,
                    extra::Err<Rich<'src, char>>,
                >,
            >;
            recursive(|parts_parser: PartsRecursive<'src, 'ident_parser>| {
                let placeholder_parser = Placeholder::chumsky_parser(ident_parser, parts_parser);
                TemplatePart::chumsky_parser(placeholder_parser)
                    .repeated()
                    .collect()
            })
        }
    }

    impl TemplatePart {
        /// Differentiates between different template part types.
        #[must_use]
        pub fn chumsky_parser<'src>(
            placeholder_parser: impl ChumskyParser<'src, Placeholder> + Clone,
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

    impl Placeholder {
        /// Extracts `x` from `{x}` or `{#x}...{/x}` and dfferentiates between
        /// different placeholder types.
        ///
        /// `parts_parser` parses the children of markup.
        /// They aren't checked here: [`Template::new`] checks the whole
        /// message, including its children.
        #[must_use]
        pub fn chumsky_parser<'src>(
            ident_parser: &impl ChumskyParser<'src, Identifier>,
            parts_parser: impl ChumskyParser<'src, Vec<TemplatePart>> + Clone,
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
                    .then(parts_parser)
                    .then(markup_tag('/').map_with(|name, e| (name, e.span())))
                    .validate(
                        |((name, children), (closing_name, closing_span)), _, emitter| {
                            if name != closing_name {
                                let message = "this closing tag doesn't match the opening one";
                                emitter.emit(Rich::custom(closing_span, message));
                            }
                            let children = Template { parts: children };
                            Self::Markup(Markup { name, children })
                        },
                    )
            };
            choice((variable, markup))
        }
    }
}

#[cfg(test)]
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

    fn parts(raw: &str) -> Vec<TemplatePart> {
        let word_parser = Word::chumsky_parser();
        let ident_parser = Identifier::chumsky_parser(&word_parser);
        Template::parts_chumsky_parser(&ident_parser)
            .mulan_parse(raw)
            .unwrap()
    }

    fn template(raw: &str) -> Template {
        Template::new(parts(raw)).unwrap()
    }

    fn pseudo_template(raw_parts: &[PseudoTemplatePart]) -> Template {
        let parts = {
            raw_parts
                .iter()
                .map(|part| match part {
                    Txt(it) => TemplatePart::Text(CompactString::new(it)),
                    Var(it) => TemplatePart::Placeholder(Placeholder::Variable(identifier(it))),
                    Mkp(name, children) => TemplatePart::Placeholder(Placeholder::Markup(Markup {
                        name: identifier(name),
                        children: pseudo_template(children),
                    })),
                })
                .collect()
        };
        Template { parts }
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
        let parts_parser = Template::parts_chumsky_parser(&ident_parser);
        let actual_output = parts_parser.mulan_parse(input).ok();
        let expected_output = expected_output.map(|raw_parts| pseudo_template(raw_parts).parts);
        assert_eq!(actual_output, expected_output);
    }

    #[rstest]
    #[expect(clippy::single_range_in_vec_init, reason = "a list of spans")]
    #[case("{#a}x{/b}", &[5..9])]
    #[case("{#a}{#b}{/a}{/b}", &[8..12, 12..16])]
    fn parse_mismatched_closing_tags(
        #[case] input: &str,
        #[case] expected_spans: &[std::ops::Range<usize>],
    ) {
        let word_parser = Word::chumsky_parser();
        let ident_parser = Identifier::chumsky_parser(&word_parser);
        let parts_parser = Template::parts_chumsky_parser(&ident_parser);
        let actual_output = {
            parts_parser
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
    #[case("{#b}x{/b}{#b}y{/b}", Ok(()))]
    #[case("{b} and {#b}x{/b}", Err(["b"].as_slice()))]
    #[case("{#a}{a}{/a}", Err(["a"].as_slice()))]
    #[case("{a}{#a}{/a}{b}{#c}{/c}{c}{a}", Err(["a", "c"].as_slice()))]
    fn new(#[case] input: &str, #[case] expected_output: Result<(), &[&str]>) {
        let actual_output = {
            Template::new(parts(input))
                .map(drop)
                .map_err(|conflicts| conflicts.into_iter().collect::<Vec<_>>())
        };
        let expected_output = {
            expected_output.map_err(|conflicts| {
                conflicts
                    .iter()
                    .copied()
                    .map(identifier)
                    .collect::<Vec<_>>()
            })
        };
        assert_eq!(actual_output, expected_output);
    }

    #[rstest]
    #[case("", &[])]
    #[case(
        "{a}{#b}{c}{/b}{a}",
        &[("a", ParameterType::String), ("b", ParameterType::Markup), ("c", ParameterType::String)],
    )]
    #[case("{#b}x{/b}{#b}y{/b}", &[("b", ParameterType::Markup)])]
    fn parameters(#[case] input: &str, #[case] expected_output: &[(&str, ParameterType)]) {
        let template = template(input);
        let actual_output = {
            template
                .parameters()
                .into_iter()
                .map(|(name, data_type)| (name.clone(), data_type))
                .collect::<Vec<_>>()
        };
        let expected_output = {
            expected_output
                .iter()
                .map(|&(name, data_type)| (identifier(name), data_type))
                .collect::<Vec<_>>()
        };
        assert_eq!(actual_output, expected_output);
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
