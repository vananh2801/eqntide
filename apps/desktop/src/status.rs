//! Localized UI messages with named arguments and dynamic diagnostic details.

use crate::i18n::{self, Language, TextKey};
use serde::{Deserialize, Serialize};
use std::fmt;

/// A message carried between workers, the desktop event loop and the UI.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum StatusMessage {
    /// No message to display.
    #[default]
    Empty,
    /// A catalog key with optional named arguments.
    Text(TextKey, Vec<(String, Self)>),
    /// A detail supplied by the OS, conversion engine or remote service.
    Detail(String),
}

impl StatusMessage {
    /// Creates a message from a catalog template and verbatim arguments.
    pub(crate) fn format(key: TextKey, args: &[(&str, &str)]) -> Self {
        Self::with_messages(
            key,
            args.iter().map(|&(name, value)| (name, Self::from(value))),
        )
    }

    /// Creates a message whose arguments may themselves require translation.
    pub(crate) fn with_messages<'a>(
        key: TextKey,
        args: impl IntoIterator<Item = (&'a str, Self)>,
    ) -> Self {
        Self::Text(
            key,
            args.into_iter()
                .map(|(name, message)| (name.to_owned(), message))
                .collect(),
        )
    }

    /// Creates a message with one dynamic diagnostic argument.
    pub(crate) fn with_detail(key: TextKey, name: &str, detail: impl fmt::Display) -> Self {
        Self::with_messages(key, [(name, Self::Detail(detail.to_string()))])
    }

    /// Reports whether the status bar has a message to show.
    pub(crate) fn is_empty(&self) -> bool {
        matches!(self, Self::Empty) || matches!(self, Self::Detail(detail) if detail.is_empty())
    }

    /// Drops the current message.
    pub(crate) fn clear(&mut self) {
        *self = Self::Empty;
    }

    /// Formats the message and all nested arguments in the selected language.
    pub(crate) fn localized(&self, language: Language) -> String {
        match self {
            Self::Empty => String::new(),
            Self::Detail(detail) => detail.clone(),
            Self::Text(key, args) if args.is_empty() => i18n::text(language, *key).into(),
            Self::Text(key, args) => {
                let values: Vec<_> = args
                    .iter()
                    .map(|(name, value)| (name.as_str(), value.localized(language)))
                    .collect();
                let args: Vec<_> = values
                    .iter()
                    .map(|(name, value)| (*name, value.as_str()))
                    .collect();
                i18n::format_text(language, *key, &args)
            }
        }
    }
}

impl From<TextKey> for StatusMessage {
    fn from(key: TextKey) -> Self {
        Self::Text(key, Vec::new())
    }
}

impl From<String> for StatusMessage {
    fn from(detail: String) -> Self {
        Self::Detail(detail)
    }
}

impl From<&str> for StatusMessage {
    fn from(detail: &str) -> Self {
        Self::Detail(detail.to_owned())
    }
}

impl fmt::Display for StatusMessage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.localized(Language::En))
    }
}
