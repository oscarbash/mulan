//! See [`Identifier`].

use std::convert::identity;

use compact_str::format_compact;
use mitsein::compact_string1::{CompactString1, CompactString1Ext as _};
use mitsein::vec1::Vec1;
use mulan_config::Case;

/// A name that can be converted to an
/// [identifier](https://en.wikipedia.org/wiki/Identifier_(computer_languages))
/// in any major programming language.
///
/// Has a relatively strict lexical form: e.g., ASCII-only, no whitespace,
/// every word starts with a Latin letter, etc.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Identifier {
    words: Vec1<Word>,
}

impl Identifier {
    /// Formats this identifier as a message template variable (e.g., `{foo}`).
    #[must_use]
    pub fn variable_preview(&self, config: &mulan_config::Config) -> CompactString1 {
        let preview = format_compact!("{{{}}}", self.to_compact_string1(config.key_case));
        CompactString1::try_from(preview).expect("non-empty")
    }

    #[must_use]
    pub fn to_compact_string1(&self, case: Case) -> CompactString1 {
        use Case as C;
        match case {
            C::Kebab => self.to_kebab_case(),
            C::Pascal => self.to_pascal_case(),
            C::Snake => self.to_snake_case(),
        }
    }

    /// Converts this identifier to a `kebab-case` string
    /// (e.g., `lorem02-ipsum67`).
    fn to_kebab_case(&self) -> CompactString1 {
        self.words
            .iter1()
            .map(|word| &word.inner)
            .join_compact1("-")
    }

    /// Converts this identifier to a `PascalCase` string
    /// (e.g., `Lorem02Ipsum67`).
    fn to_pascal_case(&self) -> CompactString1 {
        self.words
            .iter1()
            .map(|word| {
                word.inner
                    .chars1()
                    .map_first_and_then(|first| first.to_ascii_uppercase(), identity)
                    .collect1::<CompactString1>()
            })
            .join_compact1("")
    }

    /// Converts this identifier to a `snake_case` string
    /// (e.g., `lorem02_ipsum67`).
    fn to_snake_case(&self) -> CompactString1 {
        self.words
            .iter1()
            .map(|word| &word.inner)
            .join_compact1("_")
    }
}

/// A part of an [`Identifier`].
///
/// For example, the identifier `student-bs23-id006` consists of three
/// [`Word`]s: `student`, `bs23`, and `id006`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Word {
    pub(super) inner: CompactString1,
}

/// A full path to a [`crate::Node`] composed of one or more key parts.
///
/// E.g., the dotted key `frontend.user-settings.account` has parts
/// `frontend`, `user-settings`, `account`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DottedKey {
    pub(crate) parts: Vec1<Identifier>,
}

impl DottedKey {
    /// Returns the last key part.
    ///
    /// E.g., for `settings.profile.title`, this method returns `title`.
    #[must_use]
    pub fn name(&self) -> &Identifier {
        self.parts.last()
    }

    /// Converts this dotted key to a dot-separated string.
    #[must_use]
    pub fn to_compact_string1(&self, case: Case) -> CompactString1 {
        self.parts
            .iter1()
            .map(|part| part.to_compact_string1(case))
            .join_compact1(".")
    }
}

/// Defines parsers with [`mod@chumsky`].
mod parser {
    use chumsky::prelude::*;
    use mitsein::compact_string1::CompactString1;
    use mitsein::vec1::Vec1;
    use mulan_config::Case;

    use super::{DottedKey, Identifier, Word};
    use crate::chumsky_parse::ChumskyParser;

    impl Identifier {
        /// Parses an identifier written in the given case.
        #[must_use]
        pub fn chumsky_parser<'src>(case: Case) -> impl ChumskyParser<'src, Self> {
            let small_letter = one_of('a'..='z').labelled("small latin letter");
            let capital_letter = one_of('A'..='Z').labelled("capital latin letter");
            let (first_letter, separator) = match case {
                Case::Kebab => (small_letter.clone(), "-"),
                Case::Pascal => (capital_letter, ""),
                Case::Snake => (small_letter.clone(), "_"),
            };
            let consecutive_letters = small_letter.repeated().at_least(1);
            let consecutive_digits = text::digits(10);
            let letter_digit_mix = choice((consecutive_letters, consecutive_digits)).repeated();
            let word = {
                first_letter
                    .then(letter_digit_mix.to_slice())
                    .map(|(first, rest): (char, &str)| Word {
                        inner: CompactString1::from_one(first.to_ascii_lowercase()) + rest,
                    })
            };
            let next_words = {
                just(separator)
                    .ignore_then(word.clone())
                    .repeated()
                    .collect()
            };
            word.then(next_words)
                .map(|(first, next): (_, Vec<_>)| Self {
                    words: Vec1::from_head_and_tail(first, next),
                })
        }
    }

    impl DottedKey {
        #[must_use]
        pub(crate) fn chumsky_parser<'src>(
            ident_parser: &impl ChumskyParser<'src, Identifier>,
        ) -> impl ChumskyParser<'src, Self> {
            ident_parser
                .separated_by(just('.'))
                .at_least(1)
                .collect()
                .map(|segments: Vec<_>| Self {
                    parts: segments.try_into().expect(".at_least(1)"),
                })
        }
    }
}

#[cfg(test)]
mod tests {
    use mitsein::iter1::IteratorExt as _;
    use rstest::rstest;

    use super::*;
    use crate::chumsky_parse::ChumskyParser as _;

    #[rstest]
    #[case(Case::Kebab, "e", Some(["e"].as_slice()))]
    #[case(Case::Kebab, "foo", Some(["foo"].as_slice()))]
    #[case(Case::Kebab, "lorem-ipsum", Some(["lorem", "ipsum"].as_slice()))]
    #[case(Case::Kebab, "aa-aa-aa", Some(["aa", "aa", "aa"].as_slice()))]
    #[case(Case::Kebab, "i18n", Some(["i18n"].as_slice()))]
    #[case(Case::Kebab, "r2-d2", Some(["r2", "d2"].as_slice()))]
    #[case(
        Case::Kebab,
        "v3ry-l0n9-str1n9-of-l3tt3rs-and-d1g1ts",
        Some(["v3ry", "l0n9", "str1n9", "of", "l3tt3rs", "and", "d1g1ts"].as_slice()),
    )]
    #[case(Case::Kebab, "fn", Some(["fn"].as_slice()))]
    #[case(Case::Kebab, "def", Some(["def"].as_slice()))]
    #[case(Case::Kebab, "gen", Some(["gen"].as_slice()))]
    #[case(Case::Kebab, "for", Some(["for"].as_slice()))]
    #[case(Case::Kebab, "in", Some(["in"].as_slice()))]
    #[case(Case::Kebab, "if", Some(["if"].as_slice()))]
    #[case(Case::Kebab, "while", Some(["while"].as_slice()))]
    #[case(Case::Kebab, "not", Some(["not"].as_slice()))]
    #[case(Case::Kebab, "let", Some(["let"].as_slice()))]
    #[case(Case::Kebab, "", None)]
    #[case(Case::Kebab, " ", None)]
    #[case(Case::Kebab, "7", None)]
    #[case(Case::Kebab, "7up", None)]
    #[case(Case::Kebab, "r-2-d-2", None)]
    #[case(Case::Kebab, "a_b", None)]
    #[case(Case::Kebab, " a-b", None)]
    #[case(Case::Kebab, "a-b ", None)]
    #[case(Case::Kebab, "aa-", None)]
    #[case(Case::Kebab, "-aa", None)]
    #[case(Case::Kebab, "a-A", None)]
    #[case(Case::Kebab, "A", None)]
    #[case(Case::Kebab, "a.a", None)]
    #[case(Case::Kebab, "a b", None)]
    #[case(Case::Kebab, "ALLCAPS", None)]
    #[case(Case::Kebab, "oneCapital", None)]
    #[case(Case::Kebab, "apostrophe'", None)]
    #[case(Case::Kebab, "diacriticñ", None)]
    #[case(Case::Kebab, "cyrillicж", None)]
    #[case(Case::Kebab, "dash-", None)]
    #[case(Case::Kebab, "underscore_", None)]
    #[case(Case::Kebab, "colon:", None)]
    #[case(Case::Kebab, "semi;", None)]
    #[case(Case::Kebab, "at@", None)]
    #[case(Case::Kebab, "amp&", None)]
    #[case(Case::Kebab, "star*", None)]
    #[case(Case::Kebab, "hash#", None)]
    #[case(Case::Kebab, "slash/", None)]
    #[case(Case::Kebab, "dot.", None)]
    #[case(Case::Kebab, "newline\n", None)]
    #[case(Case::Pascal, "Foo", Some(["foo"].as_slice()))]
    #[case(Case::Pascal, "HttpStatus", Some(["http", "status"].as_slice()))]
    #[case(Case::Pascal, "HTTPStatus", Some(["h", "t", "t", "p", "status"].as_slice()))]
    #[case(Case::Pascal, "Http2Status", Some(["http2", "status"].as_slice()))]
    #[case(Case::Pascal, "", None)]
    #[case(Case::Pascal, "foo", None)]
    #[case(Case::Pascal, "fooBar", None)]
    #[case(Case::Pascal, "Foo-Bar", None)]
    #[case(Case::Pascal, "Foo_Bar", None)]
    #[case(Case::Pascal, "Foo Bar", None)]
    #[case(Case::Pascal, "2Foo", None)]
    #[case(Case::Snake, "foo", Some(["foo"].as_slice()))]
    #[case(Case::Snake, "foo_bar2", Some(["foo", "bar2"].as_slice()))]
    #[case(Case::Snake, "foo-bar", None)]
    #[case(Case::Snake, "foo_", None)]
    #[case(Case::Snake, "Foo", None)]
    fn parse(#[case] case: Case, #[case] input: &str, #[case] expected_output: Option<&[&str]>) {
        let parser = Identifier::chumsky_parser(case);
        let actual_output = parser.mulan_parse(input).ok();
        let expected_output = expected_output.map(|raw_words| {
            let words = {
                raw_words
                    .iter()
                    .try_into_iter1()
                    .unwrap()
                    .map(|&it| Word {
                        inner: it.try_into().unwrap(),
                    })
                    .collect1()
            };
            Identifier { words }
        });
        assert_eq!(actual_output, expected_output);
    }

    #[rstest]
    #[case("e", "e")]
    #[case("foo", "foo")]
    #[case("lorem-ipsum", "lorem-ipsum")]
    #[case("aa-aa-aa", "aa-aa-aa")]
    #[case("i18n", "i18n")]
    #[case("r2-d2", "r2-d2")]
    #[case(
        "v3ry-l0n9-str1n9-of-l3tt3rs-and-d1g1ts",
        "v3ry-l0n9-str1n9-of-l3tt3rs-and-d1g1ts"
    )]
    fn to_kebab_case(#[case] input: &str, #[case] expected_output: &str) {
        let parser = Identifier::chumsky_parser(Case::Kebab);
        let identifier = parser.mulan_parse(input).unwrap();
        let actual_output = identifier.to_kebab_case();
        assert_eq!(actual_output, expected_output);
    }

    #[rstest]
    #[case("e", "E")]
    #[case("foo", "Foo")]
    #[case("lorem-ipsum", "LoremIpsum")]
    #[case("aa-aa-aa", "AaAaAa")]
    #[case("i18n", "I18n")]
    #[case("r2-d2", "R2D2")]
    #[case(
        "v3ry-l0n9-str1n9-of-l3tt3rs-and-d1g1ts",
        "V3ryL0n9Str1n9OfL3tt3rsAndD1g1ts"
    )]
    fn to_pascal_case(#[case] input: &str, #[case] expected_output: &str) {
        let parser = Identifier::chumsky_parser(Case::Kebab);
        let identifier = parser.mulan_parse(input).unwrap();
        let actual_output = identifier.to_pascal_case();
        assert_eq!(actual_output, expected_output);
    }

    #[rstest]
    #[case("e", "e")]
    #[case("foo", "foo")]
    #[case("lorem-ipsum", "lorem_ipsum")]
    #[case("aa-aa-aa", "aa_aa_aa")]
    #[case("i18n", "i18n")]
    #[case("r2-d2", "r2_d2")]
    #[case(
        "v3ry-l0n9-str1n9-of-l3tt3rs-and-d1g1ts",
        "v3ry_l0n9_str1n9_of_l3tt3rs_and_d1g1ts"
    )]
    fn to_snake_case(#[case] input: &str, #[case] expected_output: &str) {
        let parser = Identifier::chumsky_parser(Case::Kebab);
        let identifier = parser.mulan_parse(input).unwrap();
        let actual_output = identifier.to_snake_case();
        assert_eq!(actual_output, expected_output);
    }

    #[rstest]
    #[case("", None)]
    #[case(" ", None)]
    #[case(".", None)]
    #[case(".a", None)]
    #[case("a.", None)]
    #[case("a ", None)]
    #[case(" a", None)]
    #[case("a", Some(["a"].as_slice()))]
    #[case("a1", Some(["a1"].as_slice()))]
    #[case("foo.bar", Some(["foo", "bar"].as_slice()))]
    #[case("foo1.bar2", Some(["foo1", "bar2"].as_slice()))]
    #[case("foo1.bar2.baz", Some(["foo1", "bar2", "baz"].as_slice()))]
    #[case("foo-1.bar-2", None)]
    #[case("foo1. bar2", None)]
    #[case("foo1 .bar2", None)]
    #[case("foo1 bar2", None)]
    fn parse_dotted_key(#[case] input: &str, #[case] expected_output: Option<&[&str]>) {
        let ident_parser = Identifier::chumsky_parser(Case::Kebab);
        let key_parser = DottedKey::chumsky_parser(&ident_parser);
        let actual_output = key_parser.mulan_parse(input).ok();
        let expected_output = expected_output.map(|raw_parts| {
            let parts = {
                raw_parts
                    .iter()
                    .try_into_iter1()
                    .unwrap()
                    .map(|part| ident_parser.mulan_parse(part).unwrap())
                    .collect1()
            };
            DottedKey { parts }
        });
        assert_eq!(actual_output, expected_output);
    }
}
