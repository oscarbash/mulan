//! Generates Rust structs from Mulan messages.

use std::collections::BTreeMap;
use std::iter;

use compact_str::{CompactString, CompactStringExt as _, format_compact};
use indoc::formatdoc;
use itertools::Itertools as _;

use crate::rust::message::generate_message;
use crate::rust::{INDENT, name};

#[derive(Debug)]
pub struct Struct<'src> {
    translations: &'src mulan_parser::Translations,

    /// The struct fields.
    parameters: BTreeMap<&'src mulan_parser::Identifier, mulan_parser::ParameterType>,
}

impl<'src> Struct<'src> {
    pub fn new(translations: &'src mulan_parser::Translations) -> Self {
        Self {
            translations,
            parameters: translations.parameters(),
        }
    }

    pub fn generate(&self, config: &mulan_config::Config, key: &mulan_parser::DottedKey) -> String {
        let name = &self::name::structure(key.name());
        formatdoc! {"
            {doc_comment}
            #[must_use]
            pub struct {name}{generics}{body}

            {impl_block}\
            ",
            doc_comment = self.doc_comment(config, key),
            generics = self.gen_generics(),
            body = self.gen_body(),
            impl_block = self.gen_impl(name),
        }
    }

    fn doc_comment(&self, config: &mulan_config::Config, key: &mulan_parser::DottedKey) -> String {
        let preview = self.translations.markdown_preview(config);
        let preview = preview.as_ref().map_or("_empty message_", AsRef::as_ref);
        formatdoc! {"
            /// `{key}`
            ///
            /// {markdown_preview}\
            ",
            key = key.to_compact_string1(config.key_case),
            markdown_preview = indent::indent_with("/// ", preview),
        }
    }

    /// Names of the parameters with the given type.
    fn names_of(
        &self,
        data_type: mulan_parser::ParameterType,
    ) -> impl Iterator<Item = &mulan_parser::Identifier> {
        self.parameters
            .iter()
            .filter(move |&(_, &it)| it == data_type)
            .map(|(&name, _)| name)
    }

    /// Whether the struct has markup fields (and so, generic types).
    fn has_markup(&self) -> bool {
        self.names_of(mulan_parser::ParameterType::Markup)
            .next()
            .is_some()
    }

    /// E.g., `<'name, BoldFn>`: a lifetime for each string field,
    /// then a generic type for each markup field.
    fn gen_generics(&self) -> CompactString {
        self.gen_generic_list(self::name::lifetime)
    }

    /// E.g., `<'_, BoldFn>`: the generics of the struct as used
    /// in an `impl` block.
    fn gen_generic_args(&self) -> CompactString {
        self.gen_generic_list(|_| CompactString::const_new("'_"))
    }

    /// Lists lifetimes (made by `lifetime` from a string parameter)
    /// and then markup types in angle brackets, if there are any.
    fn gen_generic_list(
        &self,
        lifetime: impl Fn(&mulan_parser::Identifier) -> CompactString,
    ) -> CompactString {
        use mulan_parser::ParameterType as Pt;
        let lifetimes = self.names_of(Pt::String).map(lifetime);
        let types = self.names_of(Pt::Markup).map(self::name::markup_type);
        let generics = lifetimes.chain(types).join_compact(", ");
        if generics.is_empty() {
            generics
        } else {
            format_compact!("<{generics}>")
        }
    }

    /// E.g., `<BoldFn>`: the generic types an `impl` block declares.
    fn gen_impl_generics(&self) -> CompactString {
        let types = {
            self.names_of(mulan_parser::ParameterType::Markup)
                .map(self::name::markup_type)
                .join_compact(", ")
        };
        if types.is_empty() {
            types
        } else {
            format_compact!("<{types}>")
        }
    }

    /// The opening brace of the struct body or of an `impl` block,
    /// with a `where` clause for markup types if there are any.
    fn gen_opening_brace(&self) -> String {
        let bounds = {
            self.names_of(mulan_parser::ParameterType::Markup)
                .map(|name| {
                    let type_name = self::name::markup_type(name);
                    format_compact!("{type_name}: mulan_::MarkupFn,")
                })
                .join("\n")
        };
        if bounds.is_empty() {
            " {".to_owned()
        } else {
            formatdoc! {"

                where
                    {bounds}
                {{\
                ",
                bounds = indent::indent_by(INDENT, bounds),
            }
        }
    }

    fn gen_body(&self) -> String {
        use mulan_parser::ParameterType as Pt;
        if self.parameters.is_empty() {
            return ";".to_owned();
        }
        let fields = {
            self.parameters
                .iter()
                .map(|(&name, &data_type)| {
                    let field = self::name::field(name);
                    match data_type {
                        Pt::String => format_compact!(
                            "pub {field}: &{lifetime} str,",
                            lifetime = self::name::lifetime(name),
                        ),
                        Pt::Markup => formatdoc! {"
                            /// Markup function: `FnMut(String) -> impl Display`.
                            pub {field}: {type_name},\
                            ",
                            type_name = self::name::markup_type(name),
                        }
                        .into(),
                    }
                })
                .join("\n")
        };
        formatdoc! {"
            {opening_brace}
                {fields}
            }}\
            ",
            opening_brace = self.gen_opening_brace(),
            fields = indent::indent_by(INDENT, fields),
        }
    }

    fn gen_impl(&self, name: &str) -> String {
        let matching = |allow_str: bool| -> String {
            self.translations
                .others
                .iter()
                .map(move |(lang, msg)| {
                    format!(
                        "mulan_::Locale::{locale} => {result},",
                        locale = lang.tag_pascal_case(),
                        result = generate_message(msg, allow_str),
                    )
                })
                .chain(iter::once(format!(
                    "_ => {result},",
                    result = generate_message(&self.translations.main, allow_str),
                )))
                .join("\n")
        };
        if self.parameters.is_empty() {
            return formatdoc! {"
                impl {name} {{
                    #[must_use]
                    pub const fn get_in(&self, locale: mulan_::Locale) -> &'static str {{
                        match locale {{
                            {}
                        }}
                    }}
                }}\
                ",
                indent::indent_by(3 * INDENT, matching(true)),
            };
        }
        // Calling an `FnMut` field needs `self` to be mutable.
        let receiver = if self.has_markup() {
            "mut self"
        } else {
            "&self"
        };
        // `self::` makes sure `name` means the struct, even if a markup type
        // has the same name (e.g., `BoldFn` for markup `bold` in `bold-fn`).
        formatdoc! {"
            impl{impl_generics} self::{name}{generic_args}{opening_brace}
                #[must_use]
                pub fn get_in({receiver}, locale: mulan_::Locale) -> ::std::string::String {{
                    match locale {{
                        {}
                    }}
                }}
            }}\
            ",
            indent::indent_by(3 * INDENT, matching(false)),
            impl_generics = self.gen_impl_generics(),
            generic_args = self.gen_generic_args(),
            opening_brace = self.gen_opening_brace(),
        }
    }
}
