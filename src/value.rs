//! The dynamic value model.
//!
//! In Python a pampy *pattern* is just another *value* - `match_value(3, x)`
//! and `match_value(x, 3)` are both legal and behave differently. The port
//! therefore uses a single `Value` type for both sides, mirroring Python's
//! object model closely enough to reproduce every branch of `match_value`.

use std::rc::Rc;

use regex::Regex;

use crate::datetime::DateTime;
use crate::error::{Error, Result};
use crate::function::PyFunc;
use crate::types::{Builtin, TypeObj};
use crate::typing_::Typing;

/// An insertion-ordered `dict`.
#[derive(Debug, Default, Clone)]
pub struct Dict {
    pub entries: Vec<(Value, Value)>,
}

impl Dict {
    pub fn new() -> Dict {
        Dict {
            entries: Vec::new(),
        }
    }

    pub fn from_pairs(pairs: Vec<(Value, Value)>) -> Dict {
        let mut d = Dict::new();
        for (k, v) in pairs {
            d.insert(k, v);
        }
        d
    }

    /// `d[key] = value` - replaces in place, keeping the original position.
    pub fn insert(&mut self, key: Value, value: Value) {
        if let Some(slot) = self.entries.iter_mut().find(|(k, _)| *k == key) {
            slot.1 = value;
        } else {
            self.entries.push((key, value));
        }
    }

    /// `d[key]`
    pub fn get(&self, key: &Value) -> Option<&Value> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn keys(&self) -> Vec<Value> {
        self.entries.iter().map(|(k, _)| k.clone()).collect()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl PartialEq for Dict {
    /// Python compares dicts by content, not by insertion order.
    fn eq(&self, other: &Dict) -> bool {
        self.entries.len() == other.entries.len()
            && self
                .entries
                .iter()
                .all(|(k, v)| other.get(k) == Some(v))
    }
}

/// `set` / `frozenset`.
#[derive(Debug, Clone)]
pub struct SetVal {
    pub items: Vec<Value>,
    pub frozen: bool,
}

impl SetVal {
    pub fn new(items: Vec<Value>, frozen: bool) -> SetVal {
        let mut unique: Vec<Value> = Vec::new();
        for item in items {
            if !unique.contains(&item) {
                unique.push(item);
            }
        }
        SetVal {
            items: unique,
            frozen,
        }
    }
}

impl PartialEq for SetVal {
    /// `{1, 2} == frozenset({1, 2})` is `True` in Python.
    fn eq(&self, other: &SetVal) -> bool {
        self.items.len() == other.items.len() && self.items.iter().all(|i| other.items.contains(i))
    }
}

/// `range(start, stop, step)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RangeVal {
    pub start: i64,
    pub stop: i64,
    pub step: i64,
}

impl RangeVal {
    pub fn values(&self) -> Vec<Value> {
        let mut out = Vec::new();
        let mut i = self.start;
        if self.step > 0 {
            while i < self.stop {
                out.push(Value::Int(i));
                i += self.step;
            }
        } else if self.step < 0 {
            while i > self.stop {
                out.push(Value::Int(i));
                i += self.step;
            }
        }
        out
    }
}

/// An instance of a user-defined class (plain or `@dataclass`).
#[derive(Debug)]
pub struct Instance {
    pub class: TypeObj,
    /// `obj.__dict__`
    pub fields: Dict,
}

/// A member of an `Enum` subclass, e.g. `Color.RED`.
#[derive(Debug)]
pub struct EnumMember {
    pub class: TypeObj,
    pub name: String,
    pub value: Value,
}

/// A Python object.
#[derive(Clone)]
pub enum Value {
    None,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Rc<str>),
    List(Rc<Vec<Value>>),
    Tuple(Rc<Vec<Value>>),
    Dict(Rc<Dict>),
    Set(Rc<SetVal>),
    Range(RangeVal),
    /// A class object (`int`, `Dog`, `collections.abc.Iterable`, ...).
    Type(TypeObj),
    Instance(Rc<Instance>),
    EnumMember(Rc<EnumMember>),
    Function(Rc<PyFunc>),
    /// A compiled `re.Pattern`.
    Regex(Rc<Regex>),
    DateTime(DateTime),
    /// A `typing` object.
    Typing(Rc<Typing>),
    /// `_` / `ANY` - `helpers.UnderscoreType()`
    Underscore,
    /// `HEAD` - `helpers.HeadType()`
    Head,
    /// `TAIL` / `REST` - `helpers.TailType()`
    Tail,
    /// `helpers.PaddedValue`
    PaddedValue,
    /// `helpers.NoDefault`
    NoDefault,
}

impl Value {
    pub fn int(v: i64) -> Value {
        Value::Int(v)
    }

    pub fn float(v: f64) -> Value {
        Value::Float(v)
    }

    pub fn bool(v: bool) -> Value {
        Value::Bool(v)
    }

    pub fn str(v: &str) -> Value {
        Value::Str(Rc::from(v))
    }

    pub fn string(v: String) -> Value {
        Value::Str(Rc::from(v.as_str()))
    }

    pub fn list(items: Vec<Value>) -> Value {
        Value::List(Rc::new(items))
    }

    pub fn tuple(items: Vec<Value>) -> Value {
        Value::Tuple(Rc::new(items))
    }

    pub fn dict(pairs: Vec<(Value, Value)>) -> Value {
        Value::Dict(Rc::new(Dict::from_pairs(pairs)))
    }

    pub fn set(items: Vec<Value>) -> Value {
        Value::Set(Rc::new(SetVal::new(items, false)))
    }

    pub fn frozenset(items: Vec<Value>) -> Value {
        Value::Set(Rc::new(SetVal::new(items, true)))
    }

    /// `range(stop)`
    pub fn range(stop: i64) -> Value {
        Value::Range(RangeVal {
            start: 0,
            stop,
            step: 1,
        })
    }

    /// `range(start, stop, step)`
    pub fn range_full(start: i64, stop: i64, step: i64) -> Value {
        Value::Range(RangeVal { start, stop, step })
    }

    /// A built-in class object, e.g. `Value::cls(Builtin::Int)` for `int`.
    pub fn cls(b: Builtin) -> Value {
        Value::Type(TypeObj::Builtin(b))
    }

    /// Instantiate a user-defined class.
    pub fn instance(class: &TypeObj, fields: Vec<(Value, Value)>) -> Value {
        Value::Instance(Rc::new(Instance {
            class: class.clone(),
            fields: Dict::from_pairs(fields),
        }))
    }

    /// Instantiate a `@dataclass` from positional arguments, in field order.
    pub fn dataclass(class: &TypeObj, args: Vec<Value>) -> Value {
        let fields: Vec<(Value, Value)> = class
            .fields()
            .iter()
            .cloned()
            .map(Value::string)
            .zip(args)
            .collect();
        Value::instance(class, fields)
    }

    pub fn enum_member(class: &TypeObj, name: &str, value: Value) -> Value {
        Value::EnumMember(Rc::new(EnumMember {
            class: class.clone(),
            name: name.to_string(),
            value,
        }))
    }

    pub fn func(f: Rc<PyFunc>) -> Value {
        Value::Function(f)
    }

    /// `re.compile(pattern)`
    pub fn regex(pattern: &str) -> Result<Value> {
        Regex::new(pattern)
            .map(|r| Value::Regex(Rc::new(r)))
            .map_err(|e| Error::value_error(e.to_string()))
    }

    pub fn datetime(dt: DateTime) -> Value {
        Value::DateTime(dt)
    }

    // ---- accessors ------------------------------------------------------

    pub fn as_int(&self) -> Result<i64> {
        match self {
            Value::Int(i) => Ok(*i),
            Value::Bool(b) => Ok(*b as i64),
            _ => Err(Error::type_error("expected an int")),
        }
    }

    pub fn as_f64(&self) -> Result<f64> {
        match self {
            Value::Int(i) => Ok(*i as f64),
            Value::Float(f) => Ok(*f),
            Value::Bool(b) => Ok(*b as i64 as f64),
            _ => Err(Error::type_error("expected a number")),
        }
    }

    pub fn as_str(&self) -> Result<&str> {
        match self {
            Value::Str(s) => Ok(s),
            _ => Err(Error::type_error("expected a str")),
        }
    }

    pub fn as_datetime(&self) -> Result<DateTime> {
        match self {
            Value::DateTime(dt) => Ok(*dt),
            _ => Err(Error::type_error("expected a datetime")),
        }
    }

    /// The elements yielded by `iter(value)`, or `None` when the value is not
    /// iterable.
    pub fn iter_items(&self) -> Option<Vec<Value>> {
        match self {
            Value::List(items) | Value::Tuple(items) => Some(items.as_ref().clone()),
            Value::Set(s) => Some(s.items.clone()),
            Value::Dict(d) => Some(d.keys()),
            Value::Range(r) => Some(r.values()),
            Value::Str(s) => Some(s.chars().map(|c| Value::string(c.to_string())).collect()),
            _ => None,
        }
    }

    /// `isinstance(value, collections.abc.Iterable)`
    pub fn is_iterable(&self) -> bool {
        matches!(
            self,
            Value::List(_)
                | Value::Tuple(_)
                | Value::Set(_)
                | Value::Dict(_)
                | Value::Range(_)
                | Value::Str(_)
        )
    }

    /// `callable(value)`
    pub fn is_callable(&self) -> bool {
        matches!(self, Value::Function(_) | Value::Type(_))
    }

    /// `type(value)`
    pub fn type_of(&self) -> TypeObj {
        match self {
            Value::None => TypeObj::Builtin(Builtin::NoneType),
            Value::Bool(_) => TypeObj::Builtin(Builtin::Bool),
            Value::Int(_) => TypeObj::Builtin(Builtin::Int),
            Value::Float(_) => TypeObj::Builtin(Builtin::Float),
            Value::Str(_) => TypeObj::Builtin(Builtin::Str),
            Value::List(_) => TypeObj::Builtin(Builtin::List),
            Value::Tuple(_) => TypeObj::Builtin(Builtin::Tuple),
            Value::Dict(_) => TypeObj::Builtin(Builtin::Dict),
            Value::Set(s) => TypeObj::Builtin(if s.frozen {
                Builtin::FrozenSet
            } else {
                Builtin::Set
            }),
            Value::Range(_) => TypeObj::Builtin(Builtin::Range),
            Value::Type(_) => TypeObj::Builtin(Builtin::Type),
            Value::Instance(i) => i.class.clone(),
            Value::EnumMember(m) => m.class.clone(),
            Value::Function(_) => TypeObj::Builtin(Builtin::Function),
            Value::Regex(_) => TypeObj::Builtin(Builtin::Pattern),
            Value::DateTime(_) => TypeObj::Builtin(Builtin::DateTime),
            Value::Typing(_) => TypeObj::Builtin(Builtin::TypingObject),
            Value::Underscore => TypeObj::Builtin(Builtin::UnderscoreType),
            Value::Head => TypeObj::Builtin(Builtin::HeadType),
            Value::Tail => TypeObj::Builtin(Builtin::TailType),
            Value::PaddedValue => TypeObj::Builtin(Builtin::PaddedValueType),
            Value::NoDefault => TypeObj::Builtin(Builtin::NoDefaultType),
        }
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Value) -> bool {
        use Value::*;
        match (self, other) {
            (None, None) => true,
            // Numeric tower: `1 == True`, `1.0 == 1`, `0.0 == False`.
            (Bool(a), Bool(b)) => a == b,
            (Int(a), Int(b)) => a == b,
            (Float(a), Float(b)) => a == b,
            (Bool(_), Int(_) | Float(_)) | (Int(_) | Float(_), Bool(_)) | (Int(_), Float(_))
            | (Float(_), Int(_)) => {
                let (Ok(a), Ok(b)) = (self.as_f64(), other.as_f64()) else {
                    return false;
                };
                a == b
            }
            (Str(a), Str(b)) => a == b,
            (List(a), List(b)) => a == b,
            (Tuple(a), Tuple(b)) => a == b,
            (Dict(a), Dict(b)) => a == b,
            (Set(a), Set(b)) => a == b,
            (Range(a), Range(b)) => a.values() == b.values(),
            (Type(a), Type(b)) => a == b,
            (Instance(a), Instance(b)) => {
                if a.class.is_dataclass() && b.class.is_dataclass() {
                    a.class == b.class && a.fields == b.fields
                } else {
                    Rc::ptr_eq(a, b)
                }
            }
            (EnumMember(a), EnumMember(b)) => a.class == b.class && a.name == b.name,
            (Function(a), Function(b)) => Rc::ptr_eq(a, b),
            (Regex(a), Regex(b)) => Rc::ptr_eq(a, b) || a.as_str() == b.as_str(),
            (DateTime(a), DateTime(b)) => a == b,
            (Typing(a), Typing(b)) => a == b,
            (Underscore, Underscore)
            | (Head, Head)
            | (Tail, Tail)
            | (PaddedValue, PaddedValue)
            | (NoDefault, NoDefault) => true,
            _ => false,
        }
    }
}

impl From<i64> for Value {
    fn from(v: i64) -> Value {
        Value::Int(v)
    }
}

impl From<i32> for Value {
    fn from(v: i32) -> Value {
        Value::Int(v as i64)
    }
}

impl From<f64> for Value {
    fn from(v: f64) -> Value {
        Value::Float(v)
    }
}

impl From<bool> for Value {
    fn from(v: bool) -> Value {
        Value::Bool(v)
    }
}

impl From<&str> for Value {
    fn from(v: &str) -> Value {
        Value::str(v)
    }
}

impl From<String> for Value {
    fn from(v: String) -> Value {
        Value::string(v)
    }
}

impl From<Rc<PyFunc>> for Value {
    fn from(v: Rc<PyFunc>) -> Value {
        Value::Function(v)
    }
}

impl From<TypeObj> for Value {
    fn from(v: TypeObj) -> Value {
        Value::Type(v)
    }
}
