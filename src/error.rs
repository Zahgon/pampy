//! Error types.
//!
//! Port of the exception surface used by `pampy/pampy.py`.
//!
//! Python raises exceptions; Rust returns `Result`. `MatchError` is the only
//! exception pampy itself defines, but the library also *catches* `TypeError`
//! (in `run`) and pattern callables may raise arbitrary exceptions (caught by
//! user code, e.g. `datetime.strptime` raising `ValueError`). All of those are
//! modelled here so the control flow can be reproduced exactly.

use std::fmt;

/// A Python exception raised inside pampy or by a value it called.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// `pampy.MatchError`
    Match(String),
    /// `TypeError` - notably raised when an action is called with the wrong
    /// number of arguments, which `run()` converts into a `MatchError`.
    Type(String),
    /// `ValueError` - e.g. `datetime.strptime` on a non-matching string.
    Value(String),
    /// `StopIteration` - e.g. `peek()` on an empty iterable.
    StopIteration,
    /// `AttributeError`
    Attribute(String),
}

/// Convenience alias mirroring `pampy.MatchError` for readability at call sites.
pub type MatchError = Error;

/// Result alias used across the crate.
pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// Build a `MatchError`, the way `raise MatchError(msg)` would.
    pub fn match_error<S: Into<String>>(msg: S) -> Error {
        Error::Match(msg.into())
    }

    /// Build a `TypeError`.
    pub fn type_error<S: Into<String>>(msg: S) -> Error {
        Error::Type(msg.into())
    }

    /// Build a `ValueError`.
    pub fn value_error<S: Into<String>>(msg: S) -> Error {
        Error::Value(msg.into())
    }

    /// `isinstance(err, MatchError)`
    pub fn is_match_error(&self) -> bool {
        matches!(self, Error::Match(_))
    }

    /// `isinstance(err, TypeError)`
    pub fn is_type_error(&self) -> bool {
        matches!(self, Error::Type(_))
    }

    /// `str(exception)` - the exception message without its class name.
    pub fn message(&self) -> &str {
        match self {
            Error::Match(m)
            | Error::Type(m)
            | Error::Value(m)
            | Error::Attribute(m) => m,
            Error::StopIteration => "",
        }
    }

    /// The Python exception class name, as used by `type(err).__name__`.
    pub fn class_name(&self) -> &'static str {
        match self {
            Error::Match(_) => "MatchError",
            Error::Type(_) => "TypeError",
            Error::Value(_) => "ValueError",
            Error::StopIteration => "StopIteration",
            Error::Attribute(_) => "AttributeError",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for Error {}
