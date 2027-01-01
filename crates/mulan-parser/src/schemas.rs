//! The parent module of [`mod@locale_map`] and [`mod@bundle`].
//!
//! Defines the transformation logic from [`LocaleMap`] to [`Bundle`]
//! (see the [`transpose`] function).

use std::collections::BTreeMap;

use mitsein::iter1::IteratorExt as _;
use mitsein::vec1::Vec1;

use self::bundle::{Bundle, Namespace, Node, Translations};
use self::locale_map::{LDefinition, LDefinitionAtError, LMessage, LNamespace, LNode, LocaleMap};
use crate::DottedKey;
use crate::errors::{
    MismatchedParameter, NotAMessageError, NotANamespaceError, ParameterTypeMismatchError,
    TransposeError, UnknownParametersError,
};

pub mod bundle;
pub mod locale_map;

/// Tries to transform a [`LocaleMap`] to a [`Bundle`].
pub fn transpose(
    config: &mulan_config::Config,
    locale_map: &LocaleMap,
    main_locale: LDefinition,
) -> Result<Bundle, TransposeError> {
    let root = traverse_namespace(config, None, main_locale.root, locale_map)?;
    Ok(Bundle { root })
}

/// A brancher that, given an [`LNode`] from the main locale,
/// either processes it as a message ([`translations`])
/// or as a namespace ([`traverse_namespace`]) to get a proper [`Node`].
fn handle_node(
    config: &mulan_config::Config,
    l_node: LNode,
    key: DottedKey,
    locale_map: &LocaleMap,
) -> Result<Node, TransposeError> {
    let node = match l_node {
        LNode::Message(l_message) => {
            Node::Message(translations(config, locale_map, key, l_message)?)
        }
        LNode::Namespace(inner_namespace) => Node::Namespace(traverse_namespace(
            config,
            Some(&key),
            inner_namespace,
            locale_map,
        )?),
    };
    Ok(node)
}

/// Given an [`LMessage`] from the main locale, collects its counterparts from
/// other locales and builds a proper instance of [`Translations`].
fn translations(
    config: &mulan_config::Config,
    locale_map: &LocaleMap,
    key: DottedKey,
    main_message: LMessage,
) -> Result<Translations, TransposeError> {
    let parameters: BTreeMap<_, _> = {
        main_message
            .parameters
            .into_iter()
            .map(|(name, data_type)| (name, data_type.or_default()))
            .collect()
    };
    let mut other_translations = BTreeMap::new();
    for locale in config.locales_except_main() {
        let definition = {
            locale_map
                .locales
                .get(&locale)
                .expect("all locales should've been read when parsing `input`")
        };
        let l_node = match definition.at(&key) {
            Ok(node) => node,
            Err(e) => match e {
                LDefinitionAtError::NotFound { index: _ } => {
                    // If a locale doesn't have a message that exists
                    // in the main locale, we just skip this message.
                    // The main locale will later act as a fallback.
                    continue;
                }
                LDefinitionAtError::NotANamespace { index } => {
                    let segments = Vec1::try_from(&key.parts[..=index])
                        .expect("`..=n` slices are always non-empty");
                    let key = DottedKey { parts: segments };
                    let err = NotANamespaceError { locale, key };
                    return Err(TransposeError::NotANamespace(err));
                }
            },
        };
        let Some(message) = l_node.try_as_message_ref() else {
            let err = NotAMessageError { locale, key };
            return Err(TransposeError::NotAMessage(err));
        };
        let unknown_parameters = {
            message
                .parameters
                .keys()
                .filter(|&name| !parameters.contains_key(name))
        };
        if let Ok(unknown_parameters) = unknown_parameters.try_into_iter1() {
            return Err(TransposeError::UnknownParameters(UnknownParametersError {
                locale,
                key,
                parameters: unknown_parameters.cloned().collect1(),
            }));
        }
        let mismatched_parameters = {
            message.parameters.iter().filter_map(|(name, &found)| {
                // Unknown parameters were rejected above.
                let &expected = parameters.get(name)?;
                (!found.matches(expected)).then(|| {
                    let found = found.or_default();
                    (name.clone(), MismatchedParameter { expected, found })
                })
            })
        };
        if let Ok(mismatched_parameters) = mismatched_parameters.try_into_iter1() {
            return Err(TransposeError::ParameterTypeMismatch(
                ParameterTypeMismatchError {
                    locale,
                    key,
                    parameters: mismatched_parameters.collect1(),
                },
            ));
        }
        other_translations.insert(locale, message.template.clone());
    }
    Ok(Translations {
        parameters,
        main: main_message.template,
        others: other_translations,
    })
}

/// Recursively goes over an [`LNamespace`] of the main locale,
/// collects corresponding nodes from other locales, and combines
/// everything into a proper [`Namespace`].
///
/// If traversing the root namespace, set `namespace_key` to [`None`].
fn traverse_namespace(
    config: &mulan_config::Config,
    namespace_key: Option<&DottedKey>,
    namespace: LNamespace,
    locale_map: &LocaleMap,
) -> Result<Namespace, TransposeError> {
    let mut map = BTreeMap::new();
    for (key_part, l_node) in namespace.map {
        let rtail = namespace_key.map_or_default(|k| k.parts.to_vec());
        let parts = Vec1::from_rtail_and_head(rtail, key_part.clone());
        let key = DottedKey { parts };
        let node = handle_node(config, l_node, key, locale_map)?;
        map.insert(key_part, node);
    }
    Ok(Namespace { map })
}
