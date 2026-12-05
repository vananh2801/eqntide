//! Transport-independent conversion failure categories and messages.

use std::fmt;

/// Failure classification shared by direct conversion callers and adapters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceErrorKind {
    /// A request contains invalid options or malformed arguments.
    InvalidInput,
    /// A requested input does not exist.
    NotFound,
    /// An equation cannot be decoded or represented in the requested format.
    Unsupported,
    /// The caller cooperatively cancelled the conversion.
    Cancelled,
    /// An otherwise valid operation failed during execution.
    Execution,
}

/// Conversion failure independent of HTTP response or CLI exit codes.
#[derive(Debug)]
pub struct ServiceError {
    /// Semantic failure category for the calling adapter to translate.
    pub kind: ServiceErrorKind,
    /// Human-readable diagnostic message.
    pub message: String,
}

impl ServiceError {
    /// Construct a conversion failure with an adapter-independent category.
    pub fn new(kind: ServiceErrorKind, message: impl ToString) -> Self {
        Self {
            kind,
            message: message.to_string(),
        }
    }
}

impl fmt::Display for ServiceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for ServiceError {}
