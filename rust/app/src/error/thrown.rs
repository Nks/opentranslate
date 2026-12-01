use super::CoreError;
use std::error::Error as StdError;

#[derive(Clone, Copy, Debug)]
pub enum Thrown<'a> {
    Core(&'a CoreError),
    Std(&'a (dyn StdError + 'a)),
    Text(&'a str),
}

impl Thrown<'_> {
    /// Reads the message the shipped formatter sees: the rendered wire line for a
    /// `CoreError`, the error's own text for a standard error, the string itself
    /// for plain text.
    #[must_use]
    pub fn raw_message(&self) -> String {
        match self {
            Self::Core(error) => error.rendered(),
            Self::Std(error) => error.to_string(),
            Self::Text(text) => (*text).to_owned(),
        }
    }
}
