//! `isinstance`, `str()` and `repr()` for [`Value`].
//!
//! `match_value` uses `isinstance` in three branches and `str(var)` when it
//! raises the "`'_'` not provided" `MatchError`, so both need Python-faithful
//! behaviour.

use std::fmt;

use crate::types::{issubclass, Builtin, TypeObj};
use crate::typing_::Typing;
use crate::value::{SetVal, Value};

/// `isinstance(value, cls)`
pub fn isinstance(value: &Value, cls: &TypeObj) -> bool {
    issubclass(&value.type_of(), cls)
}

/// `str(value)`
pub fn py_str(value: &Value) -> String {
    match value {
        Value::Str(s) => s.to_string(),
        Value::DateTime(dt) => dt.to_string(),
        other => py_repr(other),
    }
}

/// `repr(value)`
pub fn py_repr(value: &Value) -> String {
    match value {
        Value::None => "None".to_string(),
        Value::Bool(b) => if *b { "True" } else { "False" }.to_string(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => float_repr(*f),
        Value::Str(s) => quote(s),
        Value::List(items) => format!("[{}]", join(items)),
        Value::Tuple(items) => match items.len() {
            0 => "()".to_string(),
            1 => format!("({},)", py_repr(&items[0])),
            _ => format!("({})", join(items)),
        },
        Value::Dict(d) => format!(
            "{{{}}}",
            d.entries
                .iter()
                .map(|(k, v)| format!("{}: {}", py_repr(k), py_repr(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Value::Set(s) => set_repr(s),
        Value::Range(r) => {
            if r.step == 1 {
                format!("range({}, {})", r.start, r.stop)
            } else {
                format!("range({}, {}, {})", r.start, r.stop, r.step)
            }
        }
        Value::Type(t) => format!("<class '{}'>", t.name()),
        Value::Instance(i) => {
            if i.class.is_dataclass() {
                format!(
                    "{}({})",
                    i.class.name(),
                    i.fields
                        .entries
                        .iter()
                        .map(|(k, v)| format!("{}={}", py_str(k), py_repr(v)))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            } else {
                format!("<{} object>", i.class.name())
            }
        }
        Value::EnumMember(m) => format!("<{}.{}: {}>", m.class.name(), m.name, py_repr(&m.value)),
        Value::Function(f) => format!("<function {}>", f.name),
        Value::Regex(r) => format!("re.compile({})", quote(r.as_str())),
        Value::DateTime(dt) => format!(
            "datetime.datetime({}, {}, {}, {}, {})",
            dt.year, dt.month, dt.day, dt.hour, dt.minute
        ),
        Value::Typing(t) => typing_repr(t),
        Value::Underscore => "_".to_string(),
        Value::Head => "HEAD".to_string(),
        Value::Tail => "TAIL".to_string(),
        Value::PaddedValue => "PaddedValue".to_string(),
        Value::NoDefault => "NoDefault".to_string(),
    }
}

fn join(items: &[Value]) -> String {
    items.iter().map(py_repr).collect::<Vec<_>>().join(", ")
}

fn set_repr(s: &SetVal) -> String {
    if s.frozen {
        if s.items.is_empty() {
            "frozenset()".to_string()
        } else {
            format!("frozenset({{{}}})", join(&s.items))
        }
    } else if s.items.is_empty() {
        "set()".to_string()
    } else {
        format!("{{{}}}", join(&s.items))
    }
}

fn quote(s: &str) -> String {
    let escaped = s.replace('\\', "\\\\").replace('\'', "\\'");
    format!("'{}'", escaped)
}

/// Python prints `2.0`, not `2`, for an integral float.
fn float_repr(f: f64) -> String {
    if f.is_nan() {
        return "nan".to_string();
    }
    if f.is_infinite() {
        return if f > 0.0 { "inf" } else { "-inf" }.to_string();
    }
    if f.fract() == 0.0 && f.abs() < 1e16 {
        format!("{:.1}", f)
    } else {
        format!("{}", f)
    }
}

fn typing_repr(t: &Typing) -> String {
    match t {
        Typing::Any => "typing.Any".to_string(),
        Typing::Union(args) => format!("typing.Union[{}]", type_args(args)),
        Typing::NewType(nt) => nt.name.clone(),
        Typing::Generic { origin, args } => {
            let name = match origin {
                TypeObj::Builtin(Builtin::Type) => "typing.Type",
                TypeObj::Builtin(Builtin::Callable) => "typing.Callable",
                TypeObj::Builtin(Builtin::Tuple) => "typing.Tuple",
                TypeObj::Builtin(Builtin::List) => "typing.List",
                TypeObj::Builtin(Builtin::Set) => "typing.Set",
                TypeObj::Builtin(Builtin::FrozenSet) => "typing.FrozenSet",
                TypeObj::Builtin(Builtin::Dict) => "typing.Dict",
                TypeObj::Builtin(Builtin::Mapping) => "typing.Mapping",
                TypeObj::Builtin(Builtin::Iterable) => "typing.Iterable",
                other => other.name(),
            };
            format!("{}[{}]", name, type_args(args))
        }
    }
}

fn type_args(args: &[Value]) -> String {
    args.iter()
        .map(|a| match a {
            Value::Type(t) => t.name().to_string(),
            other => py_repr(other),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&py_str(self))
    }
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&py_repr(self))
    }
}
