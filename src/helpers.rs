//! Port of `pampy/helpers.py`.
//!
//! The sentinel classes (`UnderscoreType`, `HeadType`, `TailType`,
//! `PaddedValueType`, `NoDefaultType`) become variants of [`Value`], because
//! pampy only ever compares them by identity. Everything else is a direct
//! function-for-function translation.

use crate::error::{Error, Result};
use crate::types::TypeObj;
use crate::typing_::Typing;
use crate::value::Value;
use crate::value_ops::py_str;

/// `helpers.NoDefault`
pub const NO_DEFAULT: Value = Value::NoDefault;

/// `helpers.PaddedValue`
pub const PADDED_VALUE: Value = Value::PaddedValue;

/// `class BoxedArgs` - wraps the matched variable when no sub-value was
/// extracted, so `run()` can tell "one argument" from "splat these arguments".
#[derive(Debug, Clone)]
pub struct BoxedArgs {
    obj: Value,
}

impl BoxedArgs {
    pub fn new(obj: Value) -> BoxedArgs {
        BoxedArgs { obj }
    }

    pub fn get(&self) -> Value {
        self.obj.clone()
    }
}

/// ```python
/// def pairwise(l):
///     i = 0
///     while i < len(l):
///         yield l[i], l[i + 1]
///         i += 2
/// ```
pub fn pairwise(l: &[Value]) -> Vec<(Value, Value)> {
    let mut out = Vec::with_capacity(l.len() / 2);
    let mut i = 0;
    while i + 1 < l.len() {
        out.push((l[i].clone(), l[i + 1].clone()));
        i += 2;
    }
    out
}

/// ```python
/// def get_lambda_args_error_msg(action, var, err):
///     try:
///         code = inspect.getsource(action)
///         return "Error passing arguments %s here:\n%s\n%s" % (var, code, err)
///     except OSError:
///         return "Error passing arguments %s:\n%s" % (var, err)
/// ```
pub fn get_lambda_args_error_msg(action: &Value, var: &Value, err: &Error) -> String {
    match source_of(action) {
        Some(code) => format!(
            "Error passing arguments {} here:\n{}\n{}",
            py_str(var),
            code,
            err
        ),
        None => format!("Error passing arguments {}:\n{}", py_str(var), err),
    }
}

/// `inspect.getsource(action)`; `None` stands for the `OSError` case.
fn source_of(action: &Value) -> Option<String> {
    match action {
        Value::Function(f) => f.source.clone(),
        _ => None,
    }
}

/// `dataclasses.is_dataclass(value)` - true for both the class and instances.
pub fn is_dataclass(value: &Value) -> bool {
    match value {
        Value::Instance(i) => i.class.is_dataclass(),
        Value::Type(t) => t.is_dataclass(),
        _ => false,
    }
}

/// ```python
/// def get_extra(pattern):
///     return getattr(pattern, "__extra__", None) or getattr(pattern, "__origin__", None)
/// ```
pub fn get_extra(pattern: &Value) -> Option<TypeObj> {
    match pattern {
        Value::Typing(t) => t.extra(),
        _ => None,
    }
}

/// ```python
/// def peek(iter_): return next(iter(iter_))
/// ```
pub fn peek(value: &Value) -> Result<Value> {
    let items = value
        .iter_items()
        .ok_or_else(|| Error::type_error(format!("'{}' object is not iterable", value.type_of().name())))?;
    items.into_iter().next().ok_or(Error::StopIteration)
}

/// `inspect.isfunction(pattern) and hasattr(pattern, '__supertype__')`
pub fn is_newtype(pattern: &Value) -> bool {
    matches!(pattern, Value::Typing(t) if matches!(**t, Typing::NewType(_)))
}

/// `isinstance(pattern, GenericMeta)` - on Python 3.7+ that is
/// `typing._GenericAlias`, which covers both `Union[...]` and `List[int]`.
pub fn is_generic(pattern: &Value) -> bool {
    matches!(pattern, Value::Typing(t) if matches!(**t, Typing::Generic { .. } | Typing::Union(_)))
}

/// `isinstance(pattern, Union.__class__) or pattern.__origin__ == Union`
pub fn is_union(pattern: &Value) -> bool {
    matches!(pattern, Value::Typing(t) if matches!(**t, Typing::Union(_)))
}

/// `pattern == Any or is_generic(pattern) or is_union(pattern) or is_newtype(pattern)`
pub fn is_typing_stuff(pattern: &Value) -> bool {
    matches!(pattern, Value::Typing(_))
}

/// `pattern == typing.Any`
pub fn is_any(pattern: &Value) -> bool {
    matches!(pattern, Value::Typing(t) if matches!(**t, Typing::Any))
}

/// ```python
/// def get_real_type(subtype):
///     if is_newtype(subtype):
///         return get_real_type(subtype.__supertype__)
///     else:
///         return subtype
/// ```
pub fn get_real_type(subtype: &Value) -> Value {
    if let Value::Typing(t) = subtype {
        if let Typing::NewType(nt) = &**t {
            return get_real_type(&nt.supertype);
        }
    }
    subtype.clone()
}

/// `pattern.__supertype__`
pub fn supertype(pattern: &Value) -> Option<Value> {
    match pattern {
        Value::Typing(t) => match &**t {
            Typing::NewType(nt) => Some(nt.supertype.clone()),
            _ => None,
        },
        _ => None,
    }
}
