//! # Mulan Gen / Rust
//!
//! Generates bindings for the Rust programming language.
//!
//! See [`generate`].

use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::sync::LazyLock;

use aho_corasick::AhoCorasick;
use compact_str::{CompactString, CompactStringExt as _, ToCompactString as _, format_compact};
use indoc::{formatdoc, indoc};
use itertools::Itertools as _;
use mitsein::vec1::Vec1;

use crate::AUTO_GENERATED_COMMENT;
use crate::errors::{KeywordError, NameSource, RustError, RustErrors};

mod name;

const INDENT: usize = 4;

/// Returns a Rust source code string that can be used in a standalone file.
pub fn generate(
    config: &mulan_config::Config,
    bundle: &mulan_parser::Bundle,
) -> Result<String, RustErrors> {
    let mut errors = Vec::new();
    find_keywords(&bundle.root, None, &mut errors);
    if let Ok(errors) = Vec1::try_from(errors) {
        return Err(RustErrors { errors });
    }
    let bindings = Bindings {
        t: Module::new(&bundle.root, None),
    };
    Ok(bindings.generate(config))
}

/// Validates `namespace` and collects errors if it has invalid names.
fn find_keywords(
    namespace: &mulan_parser::Namespace,
    parent_key: Option<&mulan_parser::DottedKey>,
    errors: &mut Vec<RustError>,
) {
    for (key, node) in namespace.iter(parent_key) {
        use mulan_parser::Node as N;
        let name = match node {
            N::Namespace(_) => self::name::module(key.name()),
            N::Message(_) => self::name::structure(key.name()),
        };
        if self::name::is_keyword(&name) {
            errors.push(RustError::Keyword(KeywordError {
                source: NameSource::Key(key.clone()),
                keyword: name,
            }));
        }
        match node {
            N::Namespace(namespace) => find_keywords(namespace, Some(&key), errors),
            N::Message(translations) => {
                for parameter in translations.parameters().into_keys() {
                    // We only need to check `self::name::field` here.
                    // Suppose, `parameter` = `"type"` (a Rust keyword).
                    // Then, the lifetime would be `'type` (both are valid at the same time).
                    // The other generated values (`p_type` and `TypeFn`) are never keywords.
                    let field = self::name::field(parameter);
                    if self::name::is_keyword(&field) {
                        errors.push(RustError::Keyword(KeywordError {
                            source: NameSource::Parameter {
                                key: key.clone(),
                                name: parameter.clone(),
                            },
                            keyword: field,
                        }));
                    }
                }
            }
        }
    }
}

#[derive(Debug)]
struct Bindings<'src> {
    t: Module<'src>,
}

impl Bindings<'_> {
    fn generate(&self, config: &mulan_config::Config) -> String {
        formatdoc! {"
            // {auto_generated_comment}

            //! # Mulan

            #![allow(warnings)]

            #[rustfmt::skip]

            {enum_locale}

            {markup_fn}

            {mod_t}
            ",
            auto_generated_comment = indent::indent_with("// ", AUTO_GENERATED_COMMENT),
            enum_locale = Self::enum_locale(config),
            markup_fn = MARKUP_FN,
            mod_t = self.t.generate(config, None),
        }
    }

    fn enum_locale(config: &mulan_config::Config) -> String {
        let doc_comment = indent::indent_all_with(
            "/// - ",
            formatdoc! {"
                [`{main}`](Self::{main}) (main)\
                {other}\
                ",
                main = config.main_locale.tag_pascal_case(),
                other = {
                    config
                        .locales_except_main()
                        .map(|lang| format_compact!(
                            "\n[`{variant}`](Self::{variant})",
                            variant = lang.tag_pascal_case(),
                        ))
                        .concat_compact()
                },
            },
        );
        formatdoc! {"
            {doc_comment}
            #[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
            pub enum Locale {{
                {variants}
            }}\
            ",
            variants = indent::indent_by(INDENT, {
                config
                    .locales
                    .iter()
                    .map(|lang| formatdoc! {"
                        /// {tag} / {name}\
                        {default_attr}
                        {variant},\
                        ",
                        tag = lang.tag(),
                        name = lang.name(),
                        default_attr = if lang == &config.main_locale {
                            "\n#[default]"
                        } else {
                            ""
                        },
                        variant = lang.tag_pascal_case(),
                    })
                    .join_compact("\n\n")
            }),
        }
    }
}

#[derive(Debug)]
struct Module<'src> {
    structs: BTreeMap<mulan_parser::DottedKey, Struct<'src>>,
    submodules: BTreeMap<mulan_parser::DottedKey, Self>,
}

impl<'src> Module<'src> {
    fn new(
        namespace: &'src mulan_parser::Namespace,
        parent_key: Option<&mulan_parser::DottedKey>,
    ) -> Self {
        let mut structs = BTreeMap::new();
        let mut submodules = BTreeMap::new();
        for (key, node) in namespace.iter(parent_key) {
            use mulan_parser::Node as N;
            match node {
                N::Message(msg) => {
                    structs.insert(key, Struct::new(msg));
                }
                N::Namespace(ns) => {
                    let submodule = Module::new(ns, Some(&key));
                    submodules.insert(key, submodule);
                }
            }
        }
        Self {
            structs,
            submodules,
        }
    }

    fn generate(
        &self,
        config: &mulan_config::Config,
        key: Option<&mulan_parser::DottedKey>,
    ) -> String {
        let mut module_contents = Vec::new();
        if !self.structs.is_empty() {
            module_contents.push(self.gen_structs(config));
        }
        if !self.submodules.is_empty() {
            module_contents.push(self.gen_submodules(config));
        }
        #[expect(clippy::option_if_let_else, reason = "borrowed values")]
        let (doc_comment, name): (&str, &str) = if let Some(key) = key {
            (
                &format_compact!("`{name}`", name = key.to_compact_string1(config.key_case)),
                &self::name::module(key.name()),
            )
        } else {
            ("The root namespace.", "t")
        };
        // Every module gets the root of the generated file as `mulan_`.
        // This works whether the file is a crate or a module.
        // No message can shadow it: names made from keys never end with `_`.
        let root_import = if key.is_some() {
            "use super::mulan_;"
        } else {
            "use super as mulan_;"
        };
        if module_contents.is_empty() {
            formatdoc! {"
                /// {doc_comment}
                pub mod {name} {{}}\
                ",
                doc_comment = indent::indent_with("/// ", doc_comment),
            }
        } else {
            formatdoc! {"
                /// {doc_comment}
                pub mod {name} {{
                    {root_import}

                    {items}
                }}\
                ",
                doc_comment = indent::indent_with("/// ", doc_comment),
                items = indent::indent_by(INDENT, module_contents.join("\n\n")),
            }
        }
    }

    fn gen_structs(&self, config: &mulan_config::Config) -> String {
        self.structs
            .iter()
            .map(|(name, structure)| structure.generate(config, name))
            .join("\n\n")
    }

    fn gen_submodules(&self, config: &mulan_config::Config) -> String {
        self.submodules
            .iter()
            .map(|(name, submodule)| submodule.generate(config, Some(name)))
            .join("\n\n")
    }
}

#[derive(Debug)]
struct Struct<'src> {
    translations: &'src mulan_parser::Translations,

    /// The struct fields.
    parameters: BTreeMap<&'src mulan_parser::Identifier, mulan_parser::ParameterType>,
}

impl<'src> Struct<'src> {
    fn new(translations: &'src mulan_parser::Translations) -> Self {
        Self {
            translations,
            parameters: translations.parameters(),
        }
    }

    fn generate(&self, config: &mulan_config::Config, key: &mulan_parser::DottedKey) -> String {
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

/// The trait for markup fields in the generated file.
///
/// `FnMut(String) -> impl Display` can't be a bound on stable Rust,
/// and a struct bound is what lets users write closures without type
/// annotations (`|s| s.to_uppercase()`). This trait is that bound.
/// It's private: users only pass closures.
const MARKUP_FN: &str = indoc! {"
    trait MarkupFn: FnMut(String) -> <Self as MarkupFn>::Output {
        type Output: std::fmt::Display;
    }

    impl<F, O> MarkupFn for F
    where
        F: FnMut(String) -> O,
        O: std::fmt::Display,
    {
        type Output = O;
    }\
"};

fn generate_message(template: &mulan_parser::Template, allow_str: bool) -> CompactString {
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

/// Generates a `format!(...)` call for the parts of `template`.
///
/// Each markup call goes into a `let` binding (`m0`, `m1`, ...) that is
/// added to `bindings`. Inner markup comes first, so the bindings are
/// in evaluation order.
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
