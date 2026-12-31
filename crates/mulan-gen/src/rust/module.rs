//! Generates Rust modules from Mulan namespaces.

use std::collections::BTreeMap;

use compact_str::format_compact;
use indoc::formatdoc;
use itertools::Itertools as _;

use crate::rust::structure::Struct;
use crate::rust::{INDENT, name};

#[derive(Debug)]
pub struct Module<'src> {
    structs: BTreeMap<mulan_parser::DottedKey, Struct<'src>>,
    submodules: BTreeMap<mulan_parser::DottedKey, Self>,
}

impl<'src> Module<'src> {
    pub fn new(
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

    pub fn generate(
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
