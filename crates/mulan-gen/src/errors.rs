//! Error types.

use std::io;
use std::path::PathBuf;

use mitsein::compact_string1::CompactString1;
use mitsein::vec1::Vec1;
use mulan_parser::{DottedKey, Identifier};

/// Errors of [`crate::write_files`].
#[derive(Debug)]
pub enum GenError {
    /// The `generate` list in the config is not specified.
    NoTargets(NoTargetsError),

    /// Failed to generate Rust bindings.
    Rust(RustErrors),

    /// Failed to create a directory.
    CreateDir(CreateDirError),

    /// Failed to write to a file.
    WriteFile(WriteFileError),
}

/// See [`GenError::NoTargets`].
#[derive(Debug)]
pub struct NoTargetsError;

/// See [`GenError::Rust`].
#[derive(Debug)]
pub struct RustErrors {
    pub errors: Vec1<RustError>,
}

/// See [`RustErrors`].
#[derive(Debug)]
pub enum RustError {
    /// A key or parameter becomes a Rust keyword.
    Keyword(KeywordError),
}

/// See [`RustError::Keyword`].
#[derive(Debug)]
pub struct KeywordError {
    pub source: NameSource,

    /// The name as it appears in the bindings (e.g., `Self` for a message
    /// `self`).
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

/// See [`GenError::CreateDir`].
#[derive(Debug)]
pub struct CreateDirError {
    pub error: io::Error,

    /// Doesn't contain a slash (`/`) at the end.
    pub path: PathBuf,
}

/// See [`GenError::WriteFile`].
#[derive(Debug)]
pub struct WriteFileError {
    pub error: io::Error,
    pub path: PathBuf,
}
