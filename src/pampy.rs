//! Port of `pampy/pampy.py`.
//!
//! Every function below mirrors its Python counterpart one-for-one, including
//! branch order, the values it extracts and the exact error messages it
//! raises. Python's `raise MatchError(...)` becomes `Err(Error::Match(...))`,
//! and `Tuple[bool, List]` becomes `Result<(bool, Vec<Value>)>`.

use std::rc::Rc;

use crate::builtins::call_value;
use crate::error::{Error, Result};
use crate::helpers::{
    get_extra, get_lambda_args_error_msg, get_real_type, is_any, is_dataclass, is_generic,
    is_newtype, is_typing_stuff, is_union, pairwise, peek, supertype, BoxedArgs,
};
use crate::types::{issubclass, Builtin, TypeObj};
use crate::typing_;
use crate::value::{Dict, Value};
use crate::value_ops::{isinstance, py_str};

/// `_ = ANY = UnderscoreType()`
pub const UNDERSCORE: Value = Value::Underscore;
/// `_ = ANY = UnderscoreType()`
pub const ANY: Value = Value::Underscore;
/// `HEAD = HeadType()`
pub const HEAD: Value = Value::Head;
/// `REST = TAIL = TailType()`
pub const TAIL: Value = Value::Tail;
/// `REST = TAIL = TailType()`
pub const REST: Value = Value::Tail;

/// The second argument of [`run`]: either the extracted arguments (a `list`,
/// which is splatted) or a [`BoxedArgs`] (passed as a single argument).
pub enum RunArg {
    Args(Vec<Value>),
    Boxed(BoxedArgs),
}

/// ```python
/// def run(action, var):
///     if callable(action):
///         if isinstance(var, Iterable):
///             try:
///                 return action(*var)
///             except TypeError as err:
///                 raise MatchError(get_lambda_args_error_msg(action, var, err))
///         elif isinstance(var, BoxedArgs):
///             return action(var.get())
///         else:
///             return action(var)
///     else:
///         return action
/// ```
pub fn run(action: &Value, var: &RunArg) -> Result<Value> {
    if action.is_callable() {
        match var {
            RunArg::Args(items) => call_value(action, items).map_err(|err| {
                if err.is_type_error() {
                    Error::match_error(get_lambda_args_error_msg(
                        action,
                        &Value::list(items.clone()),
                        &err,
                    ))
                } else {
                    err
                }
            }),
            RunArg::Boxed(boxed) => call_value(action, &[boxed.get()]),
        }
    } else {
        Ok(action.clone())
    }
}

/// Port of `match_value(pattern, value) -> Tuple[bool, List]`.
pub fn match_value(pattern: &Value, value: &Value) -> Result<(bool, Vec<Value>)> {
    if matches!(value, Value::PaddedValue) {
        return Ok((false, vec![]));
    } else if is_typing_stuff(pattern) {
        return match_typing_stuff(pattern, value);
    } else if matches!(
        pattern,
        Value::Int(_) | Value::Float(_) | Value::Str(_) | Value::Bool(_) | Value::EnumMember(_)
    ) {
        let eq = pattern == value;
        let type_eq = pattern.type_of() == value.type_of();
        return Ok((eq && type_eq, vec![]));
    } else if matches!(pattern, Value::None) {
        return Ok((matches!(value, Value::None), vec![]));
    } else if let Value::Type(cls) = pattern {
        if isinstance(value, cls) {
            return Ok((true, vec![value.clone()]));
        }
    } else if matches!(pattern, Value::List(_) | Value::Tuple(_)) {
        return match_iterable(pattern, value);
    } else if matches!(pattern, Value::Dict(_)) {
        return match_dict(pattern, value);
    } else if pattern.is_callable() {
        let return_value = call_value(pattern, std::slice::from_ref(value))?;

        if let Value::Bool(matched) = return_value {
            return Ok((matched, vec![value.clone()]));
        } else if let Some(pair) = as_bool_list_pair(&return_value) {
            return Ok(pair);
        } else {
            return Err(Error::match_error(format!(
                "Warning! pattern function {} is not returning a boolean nor a tuple of (boolean, list), but instead {}",
                py_str(pattern),
                py_str(&return_value)
            )));
        }
    } else if let Value::Regex(regex) = pattern {
        let text = match value {
            Value::Str(s) => s.to_string(),
            other => {
                return Err(Error::type_error(format!(
                    "expected string or bytes-like object, got '{}'",
                    other.type_of().name()
                )))
            }
        };
        if let Some(captures) = regex.captures(&text) {
            let groups = (1..captures.len())
                .map(|i| {
                    captures
                        .get(i)
                        .map_or(Value::None, |m| Value::str(m.as_str()))
                })
                .collect();
            return Ok((true, groups));
        }
    } else if matches!(pattern, Value::Underscore) {
        return Ok((true, vec![value.clone()]));
    } else if matches!(pattern, Value::Head | Value::Tail) {
        return Err(Error::match_error(
            "HEAD or TAIL should only be used inside an Iterable (list or tuple).",
        ));
    } else if is_dataclass(pattern) {
        if let (Value::Instance(p), Value::Instance(v)) = (pattern, value) {
            if p.class == v.class {
                return match_dict(
                    &Value::Dict(Rc::new(p.fields.clone())),
                    &Value::Dict(Rc::new(v.fields.clone())),
                );
            }
        }
    }
    Ok((false, vec![]))
}

/// `isinstance(rv, tuple) and len(rv) == 2 and isinstance(rv[0], bool) and isinstance(rv[1], list)`
fn as_bool_list_pair(return_value: &Value) -> Option<(bool, Vec<Value>)> {
    let Value::Tuple(items) = return_value else {
        return None;
    };
    if items.len() != 2 {
        return None;
    }
    match (&items[0], &items[1]) {
        (Value::Bool(matched), Value::List(extracted)) => {
            Some((*matched, extracted.as_ref().clone()))
        }
        _ => None,
    }
}

/// Port of `match_dict(pattern, value) -> Tuple[bool, List]`.
pub fn match_dict(pattern: &Value, value: &Value) -> Result<(bool, Vec<Value>)> {
    let (Value::Dict(pattern_dict), Value::Dict(value_dict)) = (pattern, value) else {
        return Ok((false, vec![]));
    };

    let mut total_extracted: Vec<Value> = Vec::new();
    let mut still_usable_value_keys: Vec<Value> = value_dict.keys();
    let mut still_usable_pattern_keys: Vec<Value> = pattern_dict.keys();

    for (pkey, pval) in &pattern_dict.entries {
        if !still_usable_pattern_keys.contains(pkey) {
            continue;
        }
        let mut matched_left_and_right = false;
        for (vkey, vval) in &value_dict.entries {
            if !still_usable_value_keys.contains(vkey) {
                continue;
            }
            if !still_usable_pattern_keys.contains(pkey) {
                continue;
            }
            let (key_matched, key_extracted) = match_value(pkey, vkey)?;
            if key_matched {
                let (value_matched, value_extracted) = match_value(pval, vval)?;
                if value_matched {
                    total_extracted.extend(key_extracted);
                    total_extracted.extend(value_extracted);
                    matched_left_and_right = true;
                    discard(&mut still_usable_pattern_keys, pkey);
                    discard(&mut still_usable_value_keys, vkey);
                    break;
                }
            }
        }
        if !matched_left_and_right {
            return Ok((false, vec![]));
        }
    }
    Ok((true, total_extracted))
}

fn discard(keys: &mut Vec<Value>, key: &Value) {
    if let Some(index) = keys.iter().position(|k| k == key) {
        keys.remove(index);
    }
}

/// Port of `only_padded_values_follow(padded_pairs, i)`.
pub fn only_padded_values_follow(padded_pairs: &[(Value, Value)], i: usize) -> bool {
    padded_pairs
        .iter()
        .skip(i + 1)
        .all(|(pattern, _)| matches!(pattern, Value::PaddedValue))
}

/// `itertools.zip_longest(patterns, values, fillvalue=PaddedValue)`
fn zip_longest(patterns: &[Value], values: &[Value]) -> Vec<(Value, Value)> {
    let length = patterns.len().max(values.len());
    (0..length)
        .map(|i| {
            (
                patterns.get(i).cloned().unwrap_or(Value::PaddedValue),
                values.get(i).cloned().unwrap_or(Value::PaddedValue),
            )
        })
        .collect()
}

/// Port of `match_iterable(patterns, values) -> Tuple[bool, List]`.
pub fn match_iterable(patterns: &Value, values: &Value) -> Result<(bool, Vec<Value>)> {
    let (Some(pattern_items), Some(value_items)) = (patterns.iter_items(), values.iter_items())
    else {
        return Ok((false, vec![]));
    };

    let mut total_extracted: Vec<Value> = Vec::new();
    let padded_pairs = zip_longest(&pattern_items, &value_items);

    for (i, (pattern, value)) in padded_pairs.iter().enumerate() {
        if matches!(pattern, Value::Head) {
            if i != 0 {
                return Err(Error::match_error(
                    "HEAD can only be in first position of a pattern.",
                ));
            } else if matches!(value, Value::PaddedValue) {
                return Ok((false, vec![]));
            } else {
                total_extracted.push(value.clone());
            }
        } else if matches!(pattern, Value::Tail) {
            if !only_padded_values_follow(&padded_pairs, i) {
                return Err(Error::match_error(
                    "TAIL must me in last position of the pattern.",
                ));
            }
            let tail: Vec<Value> = padded_pairs[i..]
                .iter()
                .filter(|(_, value)| !matches!(value, Value::PaddedValue))
                .map(|(_, value)| value.clone())
                .collect();
            total_extracted.push(Value::list(tail));
            break;
        } else {
            let (matched, extracted) = match_value(pattern, value)?;
            if !matched {
                return Ok((false, vec![]));
            }
            total_extracted.extend(extracted);
        }
    }
    Ok((true, total_extracted))
}

/// Port of `match_typing_stuff(pattern, value) -> Tuple[bool, List]`.
pub fn match_typing_stuff(pattern: &Value, value: &Value) -> Result<(bool, Vec<Value>)> {
    if is_any(pattern) {
        match_value(&ANY, value)
    } else if is_union(pattern) {
        if let Value::Typing(typing) = pattern {
            for subpattern in typing.args() {
                let (is_matched, extracted) = match_value(subpattern, value)?;
                if is_matched {
                    return Ok((true, extracted));
                }
            }
        }
        Ok((false, vec![]))
    } else if is_newtype(pattern) {
        match_value(&supertype(pattern).expect("NewType has a __supertype__"), value)
    } else if is_generic(pattern) {
        match_generic(pattern, value)
    } else {
        Ok((false, vec![]))
    }
}

/// Port of `match_generic(pattern: Generic[T], value) -> Tuple[bool, List]`.
pub fn match_generic(pattern: &Value, value: &Value) -> Result<(bool, Vec<Value>)> {
    let Some(extra) = get_extra(pattern) else {
        return Ok((false, vec![]));
    };
    let args: Vec<Value> = match pattern {
        Value::Typing(typing) => typing.args().to_vec(),
        _ => return Ok((false, vec![])),
    };

    if extra == TypeObj::Builtin(Builtin::Type) {
        // `Type[int]` for example
        let mut real_value: Option<Value> = None;
        let mut value = value.clone();
        if is_newtype(&value) {
            real_value = Some(value.clone());
            value = get_real_type(&value);
        }
        let Value::Type(value_class) = &value else {
            return Ok((false, vec![]));
        };

        let type_ = &args[0];
        if is_any(type_) {
            return Ok((true, vec![real_value.unwrap_or_else(|| value.clone())]));
        }
        let type_ = if is_newtype(type_) {
            get_real_type(type_)
        } else {
            type_.clone()
        };
        let Value::Type(target_class) = &type_ else {
            return Err(Error::type_error("issubclass() arg 2 must be a class"));
        };

        if issubclass(value_class, target_class) {
            Ok((true, vec![real_value.unwrap_or_else(|| value.clone())]))
        } else {
            Ok((false, vec![]))
        }
    } else if extra == TypeObj::Builtin(Builtin::Callable) {
        if value.is_callable() {
            let Value::Function(function) = value else {
                // `inspect.getfullargspec` does not support classes here.
                return Ok((false, vec![]));
            };
            let argtypes: Vec<Value> = function
                .params
                .iter()
                .map(|p| p.annotation.clone().unwrap_or_else(typing_::any))
                .collect();
            let ret_type = function.returns.clone().unwrap_or_else(typing_::any);
            if *pattern == typing_::callable(argtypes, ret_type) {
                Ok((true, vec![value.clone()]))
            } else {
                Ok((false, vec![]))
            }
        } else {
            Ok((false, vec![]))
        }
    } else if extra == TypeObj::Builtin(Builtin::Tuple) {
        match_value(&Value::tuple(args), value)
    } else if issubclass(&extra, &TypeObj::Builtin(Builtin::Mapping)) {
        let (type_matched, _captured) = match_value(&Value::Type(extra), value)?;
        if !type_matched {
            return Ok((false, vec![]));
        }
        let (k_type, v_type) = (&args[0], &args[1]);

        let key_example = peek(value)?;
        let (key_matched, _captured) = match_value(k_type, &key_example)?;
        if !key_matched {
            return Ok((false, vec![]));
        }

        let Value::Dict(mapping) = value else {
            return Ok((false, vec![]));
        };
        let entry = mapping
            .get(&key_example)
            .cloned()
            .ok_or_else(|| Error::Attribute("KeyError".to_string()))?;
        let (value_matched, _captured) = match_value(v_type, &entry)?;
        if !value_matched {
            Ok((false, vec![]))
        } else {
            Ok((true, vec![value.clone()]))
        }
    } else if issubclass(&extra, &TypeObj::Builtin(Builtin::Iterable)) {
        let (type_matched, _captured) = match_value(&Value::Type(extra), value)?;
        if !type_matched {
            return Ok((false, vec![]));
        }
        let v_type = &args[0];
        let v = peek(value)?;
        let (value_matched, _captured) = match_value(v_type, &v)?;
        if !value_matched {
            Ok((false, vec![]))
        } else {
            Ok((true, vec![value.clone()]))
        }
    } else {
        Ok((false, vec![]))
    }
}

/// Match `var` against a number of potential patterns.
///
/// Equivalent to `match(var, *args)` with `strict=True` and no `default`.
pub fn match_(var: &Value, args: &[Value]) -> Result<Value> {
    match_full(var, args, Value::NoDefault, true)
}

/// Equivalent to `match(var, *args, default=default)`.
pub fn match_default(var: &Value, args: &[Value], default: Value) -> Result<Value> {
    match_full(var, args, default, true)
}

/// Equivalent to `match(var, *args, strict=strict)`.
pub fn match_strict(var: &Value, args: &[Value], strict: bool) -> Result<Value> {
    match_full(var, args, Value::NoDefault, strict)
}

/// Port of `match(var, *args, default=NoDefault, strict=True)`.
///
/// Pass `Value::NoDefault` for `default` to reproduce the "no default given"
/// case, in which an unmatched `var` raises a `MatchError` unless `_` is one of
/// the patterns.
pub fn match_full(
    var: &Value,
    args: &[Value],
    default: Value,
    strict: bool,
) -> Result<Value> {
    // `if len(args) % 2 != 0:`
    if !args.len().is_multiple_of(2) {
        return Err(Error::match_error("Every guard must have an action."));
    }

    let default = if matches!(default, Value::NoDefault) && !strict {
        Value::Bool(false)
    } else {
        default
    };

    let pairs = pairwise(args);
    let patterns: Vec<Value> = pairs.iter().map(|(patt, _)| patt.clone()).collect();

    for (patt, action) in &pairs {
        let (matched_as_value, extracted) = match_value(patt, var)?;

        if matched_as_value {
            let lambda_args = if !extracted.is_empty() {
                RunArg::Args(extracted)
            } else {
                RunArg::Boxed(BoxedArgs::new(var.clone()))
            };
            return run(action, &lambda_args);
        }
    }

    if matches!(default, Value::NoDefault) {
        if !patterns.contains(&UNDERSCORE) {
            return Err(Error::match_error(format!(
                "'_' not provided. This case is not handled:\n{}",
                py_str(var)
            )));
        }
        Ok(Value::None)
    } else {
        Ok(default)
    }
}

/// Convenience: build the `__dict__` of a dataclass-style pattern.
pub fn fields_dict(pairs: Vec<(Value, Value)>) -> Value {
    Value::Dict(Rc::new(Dict::from_pairs(pairs)))
}
