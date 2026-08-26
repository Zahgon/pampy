//! # pampy - Rust port
//!
//! Port of `pampy/__init__.py`:
//!
//! ```python
//! __version__ = '0.3.0'
//! from pampy.pampy import match, _, ANY, HEAD, TAIL, REST, MatchError
//! from pampy.pampy import match_value, match_iterable, match_dict
//! ```
//!
//! Because pampy patterns *are* Python values, this port carries a small
//! dynamic object model ([`Value`]) so that every pattern shape the original
//! library supports - literals, classes, lists/tuples, dicts, callables,
//! regexes, `typing` constructs, dataclasses, `_`/`HEAD`/`TAIL` - keeps working
//! exactly as before.

pub mod builtins;
pub mod datetime;
pub mod error;
pub mod function;
pub mod helpers;
#[allow(clippy::module_inception)]
pub mod pampy;
pub mod types;
pub mod typing_;
pub mod value;
pub mod value_ops;

/// `pampy.__version__`
pub const VERSION: &str = "0.3.0";

pub use crate::error::{Error, MatchError, Result};
pub use crate::pampy::{
    match_, match_default, match_dict, match_full, match_iterable, match_strict, match_typing_stuff,
    match_value, run, RunArg, ANY, HEAD, REST, TAIL, UNDERSCORE,
};
pub use crate::value::{Dict, Instance, RangeVal, SetVal, Value};

pub use crate::function::{Param, PyFunc};
pub use crate::types::{Builtin, ClassInfo, TypeObj};

/// Build a `list` from expressions convertible into [`Value`].
#[macro_export]
macro_rules! plist {
    () => { $crate::Value::list(vec![]) };
    ($($item:expr),+ $(,)?) => {
        $crate::Value::list(vec![$($crate::Value::from($item)),+])
    };
}

/// Build a `tuple` from expressions convertible into [`Value`].
#[macro_export]
macro_rules! ptuple {
    () => { $crate::Value::tuple(vec![]) };
    ($($item:expr),+ $(,)?) => {
        $crate::Value::tuple(vec![$($crate::Value::from($item)),+])
    };
}

/// Build a `dict` literal: `pdict!{"a" => 1, UNDERSCORE => 2}`.
#[macro_export]
macro_rules! pdict {
    () => { $crate::Value::dict(vec![]) };
    ($($key:expr => $value:expr),+ $(,)?) => {
        $crate::Value::dict(vec![$(($crate::Value::from($key), $crate::Value::from($value))),+])
    };
}

/// Build the alternating `pattern, action, ...` argument list of `match`.
#[macro_export]
macro_rules! pargs {
    ($($item:expr),* $(,)?) => {
        vec![$($crate::Value::from($item)),*]
    };
}

/// Shorthands used heavily by the ported test-suite.
pub mod prelude {
    use std::rc::Rc;

    use crate::builtins;
    use crate::error::Result;
    use crate::function::PyFunc;
    use crate::types::Builtin;
    use crate::value::Value;

    /// `int`
    pub fn int_t() -> Value {
        Value::cls(Builtin::Int)
    }
    /// `float`
    pub fn float_t() -> Value {
        Value::cls(Builtin::Float)
    }
    /// `str`
    pub fn str_t() -> Value {
        Value::cls(Builtin::Str)
    }
    /// `bool`
    pub fn bool_t() -> Value {
        Value::cls(Builtin::Bool)
    }
    /// `list`
    pub fn list_t() -> Value {
        Value::cls(Builtin::List)
    }
    /// `tuple`
    pub fn tuple_t() -> Value {
        Value::cls(Builtin::Tuple)
    }
    /// `dict`
    pub fn dict_t() -> Value {
        Value::cls(Builtin::Dict)
    }
    /// `set`
    pub fn set_t() -> Value {
        Value::cls(Builtin::Set)
    }
    /// `frozenset`
    pub fn frozenset_t() -> Value {
        Value::cls(Builtin::FrozenSet)
    }
    /// `datetime.datetime`
    pub fn datetime_t() -> Value {
        Value::cls(Builtin::DateTime)
    }
    /// The `callable` built-in, usable as a pattern.
    pub fn callable_fn() -> Value {
        builtins::callable()
    }

    /// `lambda <arity args>: ...`
    pub fn lam<F>(source: &str, arity: usize, body: F) -> Value
    where
        F: Fn(&[Value]) -> Result<Value> + 'static,
    {
        Value::func(PyFunc::lambda(source, arity, body))
    }

    /// `lambda *args: ...`
    pub fn lam_varargs<F>(source: &str, body: F) -> Value
    where
        F: Fn(&[Value]) -> Result<Value> + 'static,
    {
        Value::func(PyFunc::lambda_varargs(source, body))
    }

    /// Re-export so tests can build annotated functions.
    pub fn function(f: Rc<PyFunc>) -> Value {
        Value::func(f)
    }
}
