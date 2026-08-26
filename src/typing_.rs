//! The `typing` objects pampy understands.
//!
//! `helpers.is_typing_stuff` treats four shapes specially: `Any`, `Union[...]`,
//! `NewType(...)` and any generic alias (`List[int]`, `Type[X]`,
//! `Callable[[int], float]`, `Dict[str, int]`, ...). Each is modelled here with
//! the two attributes pampy actually reads: `__origin__`/`__extra__` and
//! `__args__` (plus `__supertype__` for `NewType`).

use std::rc::Rc;

use crate::types::{Builtin, TypeObj};
use crate::value::Value;

/// `NewType("Name", SuperType)`.
#[derive(Debug)]
pub struct NewTypeDef {
    pub name: String,
    /// `nt.__supertype__`
    pub supertype: Value,
}

/// A `typing` module object.
#[derive(Debug)]
pub enum Typing {
    /// `typing.Any`
    Any,
    /// `Union[...]` / `Optional[...]`; the payload is `__args__`.
    Union(Vec<Value>),
    /// A `NewType`. Compares by identity, like the function `typing.NewType`
    /// returns on Python 3.6-3.9.
    NewType(Rc<NewTypeDef>),
    /// Any other subscripted generic: `origin` is `__origin__`, `args` is
    /// `__args__`.
    Generic { origin: TypeObj, args: Vec<Value> },
}

impl Typing {
    /// `helpers.get_extra(pattern)` - `__extra__ or __origin__`.
    pub fn extra(&self) -> Option<TypeObj> {
        match self {
            Typing::Generic { origin, .. } => Some(origin.clone()),
            _ => None,
        }
    }

    /// `pattern.__args__`
    pub fn args(&self) -> &[Value] {
        match self {
            Typing::Union(args) => args,
            Typing::Generic { args, .. } => args,
            _ => &[],
        }
    }
}

impl PartialEq for Typing {
    fn eq(&self, other: &Typing) -> bool {
        match (self, other) {
            (Typing::Any, Typing::Any) => true,
            // `Union` is order-insensitive in Python (it is stored as a set).
            (Typing::Union(a), Typing::Union(b)) => {
                a.len() == b.len() && a.iter().all(|x| b.contains(x))
            }
            (Typing::NewType(a), Typing::NewType(b)) => Rc::ptr_eq(a, b),
            (
                Typing::Generic {
                    origin: oa,
                    args: aa,
                },
                Typing::Generic {
                    origin: ob,
                    args: ab,
                },
            ) => oa == ob && aa == ab,
            _ => false,
        }
    }
}

/// Build `Union[...]`, flattening nested unions and de-duplicating members the
/// way `typing.Union` does.
pub fn union(args: Vec<Value>) -> Value {
    let mut flat: Vec<Value> = Vec::new();
    for arg in args {
        if let Value::Typing(t) = &arg {
            if let Typing::Union(inner) = &**t {
                for sub in inner {
                    if !flat.contains(sub) {
                        flat.push(sub.clone());
                    }
                }
                continue;
            }
        }
        if !flat.contains(&arg) {
            flat.push(arg);
        }
    }
    if flat.len() == 1 {
        // `Union[X]` is just `X`.
        return flat.pop().expect("non-empty");
    }
    Value::Typing(Rc::new(Typing::Union(flat)))
}

/// `Optional[T]` == `Union[T, None]`.
pub fn optional(arg: Value) -> Value {
    union(vec![arg, Value::Type(TypeObj::Builtin(Builtin::NoneType))])
}

/// `NewType(name, supertype)`.
pub fn new_type(name: &str, supertype: Value) -> Value {
    Value::Typing(Rc::new(Typing::NewType(Rc::new(NewTypeDef {
        name: name.to_string(),
        supertype,
    }))))
}

fn generic(origin: Builtin, args: Vec<Value>) -> Value {
    Value::Typing(Rc::new(Typing::Generic {
        origin: TypeObj::Builtin(origin),
        args,
    }))
}

/// `Type[T]`
pub fn type_of(arg: Value) -> Value {
    generic(Builtin::Type, vec![arg])
}

/// `Callable[[args...], ret]`. Python stores this flattened as
/// `__args__ == (*args, ret)`.
pub fn callable(mut args: Vec<Value>, ret: Value) -> Value {
    args.push(ret);
    generic(Builtin::Callable, args)
}

/// `Tuple[...]`
pub fn tuple(args: Vec<Value>) -> Value {
    generic(Builtin::Tuple, args)
}

/// `List[T]`
pub fn list(arg: Value) -> Value {
    generic(Builtin::List, vec![arg])
}

/// `Set[T]`
pub fn set(arg: Value) -> Value {
    generic(Builtin::Set, vec![arg])
}

/// `FrozenSet[T]`
pub fn frozen_set(arg: Value) -> Value {
    generic(Builtin::FrozenSet, vec![arg])
}

/// `Iterable[T]`
pub fn iterable(arg: Value) -> Value {
    generic(Builtin::Iterable, vec![arg])
}

/// `Dict[K, V]`
pub fn dict(key: Value, value: Value) -> Value {
    generic(Builtin::Dict, vec![key, value])
}

/// `Mapping[K, V]`
pub fn mapping(key: Value, value: Value) -> Value {
    generic(Builtin::Mapping, vec![key, value])
}

/// `typing.Any`
pub fn any() -> Value {
    Value::Typing(Rc::new(Typing::Any))
}
