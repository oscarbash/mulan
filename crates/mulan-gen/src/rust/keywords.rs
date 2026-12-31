//! Finds Mulan names that become Rust keywords.

use crate::errors::{KeywordError, NameSource};
use crate::rust::name;

/// Validates `namespace` and collects errors if it has invalid names.
pub fn find_keywords(
    namespace: &mulan_parser::Namespace,
    parent_key: Option<&mulan_parser::DottedKey>,
    errors: &mut Vec<KeywordError>,
) {
    for (key, node) in namespace.iter(parent_key) {
        use mulan_parser::Node as N;
        let name = match node {
            N::Namespace(_) => self::name::module(key.name()),
            N::Message(_) => self::name::structure(key.name()),
        };
        if self::name::is_keyword(&name) {
            errors.push(KeywordError {
                language: mulan_config::TargetLanguage::Rust,
                source: NameSource::Key(key.clone()),
                keyword: name,
            });
        }
        match node {
            N::Namespace(namespace) => find_keywords(namespace, Some(&key), errors),
            N::Message(translations) => {
                for parameter in translations.parameters().into_keys() {
                    // We only need to check `self::name::field` here.
                    // Suppose, `parameter` = `"type"` (a Rust keyword).
                    // Then, `self::name::lifetime` would return `'type`
                    // (either both are valid or both are wrong).
                    // The other generated values (`p_type` and `TypeFn`)
                    // are never keywords.
                    let field = self::name::field(parameter);
                    if self::name::is_keyword(&field) {
                        errors.push(KeywordError {
                            language: mulan_config::TargetLanguage::Rust,
                            source: NameSource::Parameter {
                                key: key.clone(),
                                name: parameter.clone(),
                            },
                            keyword: field,
                        });
                    }
                }
            }
        }
    }
}
