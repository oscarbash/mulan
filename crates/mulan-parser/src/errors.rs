//! Error types.

use std::io;
use std::path::PathBuf;
use std::range::Range;

use compact_str::CompactString;
use mitsein::btree_set1::BTreeSet1;
use mitsein::vec1::Vec1;
use mulan_config::Language;

use crate::{DottedKey, Identifier, ParameterType};

/// Errors of [`crate::Bundle::from_fs`].
#[derive(Debug)]
pub enum BundleFromFsError {
    /// Failed to build a [`crate::schemas::locale_map::LocaleMap`].
    Read(LocaleMapError),

    /// Failed to build a [`crate::Bundle`].
    Transform(TransposeError),
}

/// Errors of [`crate::schemas::locale_map::LocaleMap::from_fs`].
#[derive(Debug)]
pub enum LocaleMapError {
    /// Failed to read a file.
    ReadFile(ReadFileError),

    /// Failed to parse a YAML file according to the schema.
    Yaml(YamlError),

    /// Failed to parse Mulan-specific syntax.
    Syntax(SyntaxError),

    /// A locale is syntactically valid but makes no sense on its own.
    Semantic(SemanticError),
}

/// Errors of [`crate::schemas::locale_map::LDefinition::from_raw`].
#[derive(Debug)]
pub enum SyntaxError {
    /// A key was not parsed successfully (wrong syntax).
    InvalidKey(InvalidKeyError),

    /// A [`crate::Template`] was not parsed succesfully (wrong syntax).
    InvalidTemplate(InvalidTemplateError),
}

/// Errors of [`crate::Template::new`] while reading a locale.
#[derive(Debug)]
pub enum SemanticError {
    /// A message uses the same parameter with different types
    /// (e.g., `{b} and {#b}x{/b}`).
    ConflictingParameterTypes(ConflictingParameterTypesError),
}

/// See [`LocaleMapError::ReadFile`].
#[derive(Debug)]
pub struct ReadFileError {
    pub path: PathBuf,
    pub error: io::Error,
}

/// See [`LocaleMapError::Yaml`].
#[derive(Debug)]
pub struct YamlError {
    pub inner: Box<serde_saphyr::Error>,
    pub filename: PathBuf,
    pub source_code: String,
}

/// Errors of [`crate::schemas::transpose`].
#[derive(Debug)]
pub enum TransposeError {
    /// A key corresponding to a namespace in the main locale
    /// points to a message in another locale.
    NotANamespace(NotANamespaceError),

    /// A key corresponding to a message in the main locale
    /// points to a namespace in another locale.
    NotAMessage(NotAMessageError),

    /// A translation of a message has parameters not specified
    /// in the main translation of this message.
    UnknownParameters(UnknownParametersError),

    /// A translation of a message uses parameters with other types
    /// than the main translation of this message.
    MismatchedParameterTypes(MismatchedParameterTypesError),
}

/// See [`SyntaxError::InvalidKey`].
#[derive(Debug)]
pub struct InvalidKeyError {
    pub locale: Language,

    /// [`None`] if no parent exists (i.e., the root namespace's node).
    pub parent_key: Option<DottedKey>,

    pub errors: ChumskyAllErrors,
}

/// See [`SyntaxError::InvalidTemplate`].
#[derive(Debug)]
pub struct InvalidTemplateError {
    pub locale: Language,
    pub key: DottedKey,
    pub errors: ChumskyAllErrors,
}

/// See [`SemanticError::ConflictingParameterTypes`].
#[derive(Debug)]
pub struct ConflictingParameterTypesError {
    pub locale: Language,
    pub key: DottedKey,
    pub parameters: BTreeSet1<Identifier>,
}

/// See [`TransposeError::NotANamespace`].
#[derive(Debug)]
pub struct NotANamespaceError {
    pub locale: Language,

    /// The misinterpreted key that should point to a namespace.
    pub key: DottedKey,
}

/// See [`TransposeError::NotAMessage`].
#[derive(Debug)]
pub struct NotAMessageError {
    pub locale: Language,
    pub key: DottedKey,
}

/// See [`TransposeError::UnknownParameters`].
#[derive(Debug)]
pub struct UnknownParametersError {
    pub locale: Language,
    pub key: DottedKey,
    pub parameters: BTreeSet1<Identifier>,
}

/// See [`TransposeError::MismatchedParameterTypes`].
#[derive(Debug)]
pub struct MismatchedParameterTypesError {
    pub locale: Language,
    pub key: DottedKey,

    /// Sorted by name.
    pub parameters: Vec1<MismatchedParameter>,
}

/// A parameter in [`MismatchedParameterTypesError`].
#[derive(Debug)]
pub struct MismatchedParameter {
    pub name: Identifier,

    /// The type in the main locale.
    pub expected: ParameterType,

    /// The type in the locale with the error.
    pub found: ParameterType,
}

/// The error type of [`crate::chumsky_parse::ChumskyParser::mulan_parse`].
#[derive(Debug)]
pub struct ChumskyAllErrors {
    /// The original string we were trying to parse.
    pub source: CompactString,

    pub errors: Vec1<ChumskySingleError>,
}

/// A single error in [`ChumskyAllErrors`].
#[derive(Debug)]
pub struct ChumskySingleError {
    /// A description of the error.
    pub message: String,

    /// The problematic byte indices in the `source` string.
    pub span: Range<usize>,
}
