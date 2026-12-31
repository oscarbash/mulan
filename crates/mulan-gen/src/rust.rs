//! # Mulan Gen / Rust
//!
//! Generates bindings for the Rust programming language.
//!
//! See [`generate`].

use compact_str::{CompactStringExt as _, format_compact};
use indoc::{formatdoc, indoc};
use mitsein::vec1::Vec1;

use crate::AUTO_GENERATED_COMMENT;
use crate::errors::KeywordErrors;
use crate::rust::keywords::find_keywords;
use crate::rust::module::Module;

mod keywords;
mod message;
mod module;
mod name;
mod structure;

const INDENT: usize = 4;

/// Returns a Rust source code string that can be used in a standalone file.
pub fn generate(
    config: &mulan_config::Config,
    bundle: &mulan_parser::Bundle,
) -> Result<String, KeywordErrors> {
    let mut errors = Vec::new();
    find_keywords(&bundle.root, None, &mut errors);
    if let Ok(errors) = Vec1::try_from(errors) {
        return Err(KeywordErrors { errors });
    }
    let bindings = Bindings {
        t: Module::new(&bundle.root, None),
    };
    Ok(bindings.generate(config))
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

/// The trait for {#}markup{/} fields in the generated file.
///
/// Ideally, it would be `FnMut(String) -> impl Display`,
/// but that can't be a bound on stable Rust, so it is what it is.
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
