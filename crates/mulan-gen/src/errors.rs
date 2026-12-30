//! Error types.

use std::io;
use std::path::PathBuf;

use mitsein::compact_string1::CompactString1;
use mitsein::vec1::Vec1;
use mulan_parser::{DottedKey, Identifier};

/// Errors of [`crate::generate`].
#[derive(Debug)]
pub enum GenerateError {
    /// The `generate` list in the config is not specified.
    NoTargets(NoTargetsError),

    /// Some keys or parameters become keywords in a target language.
    Keywords(KeywordErrors),
}

/// Errors of [`crate::GeneratedFiles::write`].
#[derive(Debug)]
pub enum WriteError {
    /// Failed to create a directory.
    CreateDir(CreateDirError),

    /// Failed to write to a file.
    WriteFile(WriteFileError),
}

/// Errors of [`crate::GeneratedFiles::check`].
#[derive(Debug)]
pub enum CheckError {
    /// Failed to read a file that exists.
    ReadFile(ReadFileError),

    /// Some files need to be generated again.
    Outdated(OutdatedError),
}

/// See [`GenerateError::NoTargets`].
#[derive(Debug)]
pub struct NoTargetsError;

/// See [`GenerateError::Keywords`].
#[derive(Debug)]
pub struct KeywordErrors {
    pub errors: Vec1<KeywordError>,
}

/// See [`KeywordErrors`].
#[derive(Debug)]
pub struct KeywordError {
    pub language: mulan_config::TargetLanguage,
    pub source: NameSource,

    /// The name as it appears in the bindings
    /// (e.g., `Self` for a message `self`).
    pub keyword: CompactString1,
}

/// The key or parameter that a name in the bindings is made from.
#[derive(Debug)]
pub enum NameSource {
    /// A namespace or a message.
    Key(DottedKey),

    /// A parameter of the message at `key`.
    Parameter { key: DottedKey, name: Identifier },
}

/// See [`WriteError::CreateDir`].
#[derive(Debug)]
pub struct CreateDirError {
    pub error: io::Error,

    /// Doesn't contain a slash (`/`) at the end.
    pub path: PathBuf,
}

/// See [`WriteError::WriteFile`].
#[derive(Debug)]
pub struct WriteFileError {
    pub error: io::Error,
    pub path: PathBuf,
}

/// See [`CheckError::ReadFile`].
#[derive(Debug)]
pub struct ReadFileError {
    pub error: io::Error,
    pub path: PathBuf,
}

/// See [`CheckError::Outdated`].
#[derive(Debug)]
pub struct OutdatedError;
