//! Python built-ins that the pattern-matching code has to be able to *call*.
//!
//! `match_value` calls patterns (`pattern(value)`), `run` calls actions
//! (`action(*args)`), and both can be classes (`str`, `range`, `Point`) as well
//! as functions. `call_value` is the single dispatch point for all of that.

use std::rc::Rc;

use crate::datetime::DateTime;
use crate::error::{Error, Result};
use crate::function::{Param, PyFunc};
use crate::types::{Builtin, TypeObj};
use crate::value::{Dict, Value};
use crate::value_ops::py_str;

/// `value(*args)` - calls a function or instantiates a class.
pub fn call_value(value: &Value, args: &[Value]) -> Result<Value> {
    match value {
        Value::Function(f) => f.call(args),
        Value::Type(t) => call_type(t, args),
        other => Err(Error::type_error(format!(
            "'{}' object is not callable",
            other.type_of().name()
        ))),
    }
}

fn call_type(t: &TypeObj, args: &[Value]) -> Result<Value> {
    match t {
        TypeObj::Builtin(b) => call_builtin_type(*b, args),
        TypeObj::Class(_) => {
            if t.is_dataclass() {
                Ok(Value::dataclass(t, args.to_vec()))
            } else {
                Ok(Value::instance(t, Vec::new()))
            }
        }
    }
}

fn call_builtin_type(b: Builtin, args: &[Value]) -> Result<Value> {
    match b {
        Builtin::Str => Ok(Value::string(match args.first() {
            Some(v) => py_str(v),
            None => String::new(),
        })),
        Builtin::Int => match args.first() {
            Some(Value::Int(i)) => Ok(Value::Int(*i)),
            Some(Value::Bool(v)) => Ok(Value::Int(*v as i64)),
            Some(Value::Float(f)) => Ok(Value::Int(f.trunc() as i64)),
            Some(Value::Str(s)) => s
                .trim()
                .parse::<i64>()
                .map(Value::Int)
                .map_err(|_| Error::value_error(format!("invalid literal for int(): '{}'", s))),
            Some(other) => Err(Error::type_error(format!(
                "int() argument must be a string or a number, not '{}'",
                other.type_of().name()
            ))),
            None => Ok(Value::Int(0)),
        },
        Builtin::Float => match args.first() {
            Some(v) => v.as_f64().map(Value::Float),
            None => Ok(Value::Float(0.0)),
        },
        Builtin::Bool => Ok(Value::Bool(truthy(args.first().unwrap_or(&Value::None)))),
        Builtin::List => Ok(Value::list(iterate(args.first())?)),
        Builtin::Tuple => Ok(Value::tuple(iterate(args.first())?)),
        Builtin::Set => Ok(Value::set(iterate(args.first())?)),
        Builtin::FrozenSet => Ok(Value::frozenset(iterate(args.first())?)),
        Builtin::Dict => match args.first() {
            None => Ok(Value::Dict(Rc::new(Dict::new()))),
            Some(Value::Dict(d)) => Ok(Value::Dict(d.clone())),
            Some(_) => Err(Error::type_error("dict() expects a mapping")),
        },
        Builtin::Range => match args.len() {
            1 => Ok(Value::range(args[0].as_int()?)),
            2 => Ok(Value::range_full(args[0].as_int()?, args[1].as_int()?, 1)),
            3 => Ok(Value::range_full(
                args[0].as_int()?,
                args[1].as_int()?,
                args[2].as_int()?,
            )),
            n => Err(Error::type_error(format!(
                "range expected 1 to 3 arguments, got {}",
                n
            ))),
        },
        Builtin::DateTime => {
            if args.len() < 3 || args.len() > 7 {
                return Err(Error::type_error(format!(
                    "function takes at least 3 arguments ({} given)",
                    args.len()
                )));
            }
            let at = |i: usize| -> Result<i64> {
                match args.get(i) {
                    Some(v) => v.as_int(),
                    None => Ok(0),
                }
            };
            DateTime::new(at(0)?, at(1)?, at(2)?, at(3)?, at(4)?, at(5)?, at(6)?).map(Value::DateTime)
        }
        other => Err(Error::type_error(format!(
            "cannot instantiate '{}'",
            other.name()
        ))),
    }
}

fn iterate(value: Option<&Value>) -> Result<Vec<Value>> {
    match value {
        None => Ok(Vec::new()),
        Some(v) => v
            .iter_items()
            .ok_or_else(|| Error::type_error(format!("'{}' object is not iterable", v.type_of().name()))),
    }
}

/// `bool(value)` - Python truthiness.
pub fn truthy(value: &Value) -> bool {
    match value {
        Value::None => false,
        Value::Bool(b) => *b,
        Value::Int(i) => *i != 0,
        Value::Float(f) => *f != 0.0,
        Value::Str(s) => !s.is_empty(),
        Value::List(l) | Value::Tuple(l) => !l.is_empty(),
        Value::Dict(d) => !d.is_empty(),
        Value::Set(s) => !s.items.is_empty(),
        Value::Range(r) => !r.values().is_empty(),
        _ => true,
    }
}

/// The built-in `callable` function, as a value usable inside a pattern.
pub fn callable() -> Value {
    Value::func(PyFunc::new("callable", vec![Param::new("obj")], |args| {
        Ok(Value::Bool(args[0].is_callable()))
    }))
}

/// `functools.reduce(function, iterable)`, as a value.
pub fn reduce() -> Value {
    Value::func(PyFunc::new(
        "reduce",
        vec![Param::new("function"), Param::new("sequence")],
        |args| {
            let items = args[1]
                .iter_items()
                .ok_or_else(|| Error::type_error("reduce() arg 2 must support iteration"))?;
            let mut iter = items.into_iter();
            let mut acc = iter
                .next()
                .ok_or_else(|| Error::type_error("reduce() of empty iterable with no initial value"))?;
            for item in iter {
                acc = call_value(&args[0], &[acc, item])?;
            }
            Ok(acc)
        },
    ))
}

/// `range`, as a value (it is a class, so `callable(range)` is `True`).
pub fn range() -> Value {
    Value::cls(Builtin::Range)
}

/// `map(function, iterable)` materialised into a list.
pub fn map_values(function: &Value, iterable: &Value) -> Result<Vec<Value>> {
    let items = iterable
        .iter_items()
        .ok_or_else(|| Error::type_error("map() arg 2 must support iteration"))?;
    items
        .iter()
        .map(|item| call_value(function, std::slice::from_ref(item)))
        .collect()
}

/// `sum(iterable)` following Python's int-then-float accumulation order.
pub fn sum_values(items: &[Value]) -> Result<Value> {
    let mut int_acc: i64 = 0;
    let mut float_acc: Option<f64> = None;
    for item in items {
        match (float_acc, item) {
            (None, Value::Int(i)) => int_acc += i,
            (None, Value::Bool(b)) => int_acc += *b as i64,
            (None, Value::Float(f)) => float_acc = Some(int_acc as f64 + f),
            (Some(acc), v) => float_acc = Some(acc + v.as_f64()?),
            (None, other) => {
                return Err(Error::type_error(format!(
                    "unsupported operand type for +: '{}'",
                    other.type_of().name()
                )))
            }
        }
    }
    Ok(match float_acc {
        Some(f) => Value::Float(f),
        None => Value::Int(int_acc),
    })
}
