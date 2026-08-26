//! Python's runtime type objects.
//!
//! pampy leans on `isinstance` / `issubclass` / `type(a) == type(b)` in almost
//! every branch of `match_value`, so the port needs first-class type objects.
//! `TypeObj` is the Rust stand-in for "a class object" (`int`, `list`,
//! `collections.abc.Iterable`, or a user-defined `class Dog(Pet)`).

use std::rc::Rc;

/// The built-in / ABC classes pampy can observe at runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Builtin {
    Object,
    NoneType,
    Bool,
    Int,
    Float,
    Str,
    List,
    Tuple,
    Dict,
    Set,
    FrozenSet,
    Range,
    /// `type` - the metaclass; `isinstance(int, type)` is true.
    Type,
    /// `types.FunctionType`
    Function,
    /// `datetime.datetime`
    DateTime,
    /// `enum.Enum`
    Enum,
    /// `re.Pattern` (`typing.Pattern`)
    Pattern,
    /// `collections.abc.Iterable`
    Iterable,
    /// `collections.abc.Mapping`
    Mapping,
    /// `collections.abc.Callable`
    Callable,
    /// Internal sentinel classes from `pampy/helpers.py`.
    UnderscoreType,
    HeadType,
    TailType,
    PaddedValueType,
    NoDefaultType,
    /// The class of `typing` objects (`typing._GenericAlias` & friends).
    TypingObject,
}

impl Builtin {
    /// `cls.__name__`
    pub fn name(self) -> &'static str {
        match self {
            Builtin::Object => "object",
            Builtin::NoneType => "NoneType",
            Builtin::Bool => "bool",
            Builtin::Int => "int",
            Builtin::Float => "float",
            Builtin::Str => "str",
            Builtin::List => "list",
            Builtin::Tuple => "tuple",
            Builtin::Dict => "dict",
            Builtin::Set => "set",
            Builtin::FrozenSet => "frozenset",
            Builtin::Range => "range",
            Builtin::Type => "type",
            Builtin::Function => "function",
            Builtin::DateTime => "datetime",
            Builtin::Enum => "Enum",
            Builtin::Pattern => "Pattern",
            Builtin::Iterable => "Iterable",
            Builtin::Mapping => "Mapping",
            Builtin::Callable => "Callable",
            Builtin::UnderscoreType => "UnderscoreType",
            Builtin::HeadType => "HeadType",
            Builtin::TailType => "TailType",
            Builtin::PaddedValueType => "PaddedValueType",
            Builtin::NoDefaultType => "NoDefaultType",
            Builtin::TypingObject => "_GenericAlias",
        }
    }
}

/// A user-defined class: `class Dog(Pet): pass`, `@dataclass class Point: ...`
/// or `class Color(Enum): ...`.
#[derive(Debug)]
pub struct ClassInfo {
    pub name: String,
    pub bases: Vec<TypeObj>,
    /// `dataclasses.is_dataclass(cls)`
    pub is_dataclass: bool,
    /// Declared field order, used to build `__dict__` for dataclasses.
    pub fields: Vec<String>,
}

/// A class object, i.e. something that can appear on the right-hand side of
/// `isinstance`.
#[derive(Debug, Clone)]
pub enum TypeObj {
    Builtin(Builtin),
    Class(Rc<ClassInfo>),
}

impl TypeObj {
    /// Declare `class <name>(object)`.
    pub fn class(name: &str) -> TypeObj {
        TypeObj::subclass(name, vec![TypeObj::Builtin(Builtin::Object)])
    }

    /// Declare `class <name>(<bases...>)`.
    pub fn subclass(name: &str, bases: Vec<TypeObj>) -> TypeObj {
        TypeObj::Class(Rc::new(ClassInfo {
            name: name.to_string(),
            bases,
            is_dataclass: false,
            fields: Vec::new(),
        }))
    }

    /// Declare `@dataclass class <name>: <fields...>`.
    pub fn dataclass(name: &str, fields: &[&str]) -> TypeObj {
        TypeObj::Class(Rc::new(ClassInfo {
            name: name.to_string(),
            bases: vec![TypeObj::Builtin(Builtin::Object)],
            is_dataclass: true,
            fields: fields.iter().map(|f| f.to_string()).collect(),
        }))
    }

    /// Declare `class <name>(Enum): ...`.
    pub fn enum_class(name: &str) -> TypeObj {
        TypeObj::subclass(name, vec![TypeObj::Builtin(Builtin::Enum)])
    }

    /// `cls.__name__`
    pub fn name(&self) -> &str {
        match self {
            TypeObj::Builtin(b) => b.name(),
            TypeObj::Class(c) => &c.name,
        }
    }

    pub fn is_dataclass(&self) -> bool {
        match self {
            TypeObj::Builtin(_) => false,
            TypeObj::Class(c) => c.is_dataclass,
        }
    }

    pub fn fields(&self) -> &[String] {
        match self {
            TypeObj::Builtin(_) => &[],
            TypeObj::Class(c) => &c.fields,
        }
    }

    pub fn as_builtin(&self) -> Option<Builtin> {
        match self {
            TypeObj::Builtin(b) => Some(*b),
            TypeObj::Class(_) => None,
        }
    }
}

impl PartialEq for TypeObj {
    /// Classes compare by identity, exactly like Python.
    fn eq(&self, other: &TypeObj) -> bool {
        match (self, other) {
            (TypeObj::Builtin(a), TypeObj::Builtin(b)) => a == b,
            (TypeObj::Class(a), TypeObj::Class(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// `issubclass(sub, sup)`.
pub fn issubclass(sub: &TypeObj, sup: &TypeObj) -> bool {
    if sub == sup {
        return true;
    }
    match (sub, sup) {
        (TypeObj::Builtin(a), TypeObj::Builtin(b)) => builtin_issubclass(*a, *b),
        (TypeObj::Class(c), _) => {
            // Everything derives from `object`.
            if *sup == TypeObj::Builtin(Builtin::Object) {
                return true;
            }
            c.bases.iter().any(|base| issubclass(base, sup))
        }
        // A builtin is never a subclass of a user-defined class.
        (TypeObj::Builtin(_), TypeObj::Class(_)) => false,
    }
}

fn builtin_issubclass(sub: Builtin, sup: Builtin) -> bool {
    use Builtin::*;
    if sup == Object {
        return true;
    }
    match sup {
        Int => matches!(sub, Int | Bool),
        Iterable => matches!(
            sub,
            Str | List | Tuple | Dict | Set | FrozenSet | Range | Mapping | Iterable
        ),
        Mapping => matches!(sub, Dict | Mapping),
        Callable => matches!(sub, Function | Type | Callable),
        _ => sub == sup,
    }
}
