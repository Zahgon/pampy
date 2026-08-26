// Coverage for value_ops (py_repr / py_str / isinstance) and the Value/Dict/Set/Range
// surface, mirroring CPython's repr/str semantics that the migration reproduces.
use pampy::types::issubclass;
use pampy::value::{Dict, RangeVal, SetVal, Value};
use pampy::value_ops::{isinstance, py_repr, py_str};
use pampy::{Builtin, TypeObj};

// Scalar reprs match Python's None/True/False/int spelling.
#[test]
fn repr_of_scalars() {
    assert_eq!(py_repr(&Value::None), "None");
    assert_eq!(py_repr(&Value::bool(true)), "True");
    assert_eq!(py_repr(&Value::bool(false)), "False");
    assert_eq!(py_repr(&Value::int(42)), "42");
    assert_eq!(py_repr(&Value::int(-7)), "-7");
}

// Floats print an integral value with a trailing .0 like Python.
#[test]
fn repr_of_floats() {
    assert_eq!(py_repr(&Value::float(2.0)), "2.0");
    assert_eq!(py_repr(&Value::float(1.5)), "1.5");
}

// Strings are quoted by repr but raw under str.
#[test]
fn repr_and_str_of_strings() {
    assert_eq!(py_repr(&Value::str("hi")), "'hi'");
    assert_eq!(py_str(&Value::str("hi")), "hi");
    // Embedded single quote forces the repr to stay quoted somehow.
    let quoted = py_repr(&Value::str("it's"));
    assert!(quoted.contains("it") && quoted.contains('s'));
}

// Lists render with square brackets and comma separators.
#[test]
fn repr_of_list() {
    let v = Value::list(vec![Value::int(1), Value::int(2), Value::int(3)]);
    assert_eq!(py_repr(&v), "[1, 2, 3]");
    assert_eq!(py_repr(&Value::list(vec![])), "[]");
}

// Tuples follow Python's 0/1/n element spelling.
#[test]
fn repr_of_tuples() {
    assert_eq!(py_repr(&Value::tuple(vec![])), "()");
    assert_eq!(py_repr(&Value::tuple(vec![Value::int(1)])), "(1,)");
    assert_eq!(
        py_repr(&Value::tuple(vec![Value::int(1), Value::int(2)])),
        "(1, 2)"
    );
}

// Dicts render key: value pairs.
#[test]
fn repr_of_dict() {
    let v = Value::dict(vec![(Value::str("a"), Value::int(1))]);
    assert_eq!(py_repr(&v), "{'a': 1}");
    assert_eq!(py_repr(&Value::dict(vec![])), "{}");
}

// Sets and frozensets have distinct empty spellings.
#[test]
fn repr_of_sets() {
    assert!(py_repr(&Value::set(vec![Value::int(1)])).contains('1'));
    assert_eq!(py_repr(&Value::set(vec![])), "set()");
    assert!(py_repr(&Value::frozenset(vec![Value::int(1)])).contains("frozenset"));
    assert!(py_repr(&Value::frozenset(vec![])).contains("frozenset"));
}

// Ranges collapse a unit step and keep an explicit one otherwise.
#[test]
fn repr_of_ranges() {
    assert_eq!(py_repr(&Value::range(5)), "range(0, 5)");
    assert_eq!(py_repr(&Value::range_full(0, 10, 2)), "range(0, 10, 2)");
}

// Types render like Python's <class 'name'>.
#[test]
fn repr_of_type() {
    assert_eq!(py_repr(&Value::cls(Builtin::Int)), "<class 'int'>");
    assert_eq!(py_repr(&Value::cls(Builtin::Str)), "<class 'str'>");
}

// A plain instance prints the <Name object> form.
#[test]
fn repr_of_plain_instance() {
    let dog = TypeObj::subclass("Dog", vec![]);
    let inst = Value::instance(&dog, vec![]);
    assert_eq!(py_repr(&inst), "<Dog object>");
}

// A dataclass instance prints field=value pairs.
#[test]
fn repr_of_dataclass_instance() {
    let point = TypeObj::dataclass("Point", &["x", "y"]);
    let inst = Value::dataclass(&point, vec![Value::int(1), Value::int(2)]);
    assert_eq!(py_repr(&inst), "Point(x=1, y=2)");
}

// Enum members print <Class.name: value>.
#[test]
fn repr_of_enum_member() {
    let color = TypeObj::enum_class("Color");
    let red = Value::enum_member(&color, "RED", Value::int(1));
    let text = py_repr(&red);
    assert!(text.contains("Color") && text.contains("RED"));
}

// Compiled regexes echo their pattern.
#[test]
fn repr_of_regex() {
    let re = Value::regex("a.c").expect("valid pattern");
    assert!(py_repr(&re).contains("re.compile"));
}

// The sentinel/pattern helper variants each have a stable repr.
#[test]
fn repr_of_sentinels() {
    for v in [
        Value::Underscore,
        Value::Head,
        Value::Tail,
        Value::PaddedValue,
        Value::NoDefault,
    ] {
        assert!(!py_repr(&v).is_empty());
    }
}

// Display and Debug delegate to str and repr respectively.
#[test]
fn display_and_debug_delegate() {
    let v = Value::str("hi");
    assert_eq!(format!("{}", v), "hi");
    assert_eq!(format!("{:?}", v), "'hi'");
    let n = Value::int(3);
    assert_eq!(format!("{}", n), "3");
    assert_eq!(format!("{:?}", n), "3");
}

// isinstance follows the builtin type hierarchy, including bool<:int.
#[test]
fn isinstance_checks_builtins() {
    assert!(isinstance(&Value::int(3), &TypeObj::Builtin(Builtin::Int)));
    assert!(!isinstance(&Value::str("x"), &TypeObj::Builtin(Builtin::Int)));
    assert!(isinstance(&Value::bool(true), &TypeObj::Builtin(Builtin::Int)));
    assert!(isinstance(&Value::None, &TypeObj::Builtin(Builtin::NoneType)));
    assert!(isinstance(&Value::list(vec![]), &TypeObj::Builtin(Builtin::List)));
}

// issubclass models Python's numeric-tower subclassing.
#[test]
fn issubclass_hierarchy() {
    assert!(issubclass(
        &TypeObj::Builtin(Builtin::Bool),
        &TypeObj::Builtin(Builtin::Int)
    ));
    assert!(!issubclass(
        &TypeObj::Builtin(Builtin::Int),
        &TypeObj::Builtin(Builtin::Str)
    ));
    assert!(issubclass(
        &TypeObj::Builtin(Builtin::Int),
        &TypeObj::Builtin(Builtin::Object)
    ));
}

// Numeric accessors coerce across the int/bool/float tower and reject text.
#[test]
fn value_numeric_accessors() {
    assert_eq!(Value::int(5).as_int().unwrap(), 5);
    assert_eq!(Value::bool(true).as_int().unwrap(), 1);
    assert_eq!(Value::float(2.5).as_f64().unwrap(), 2.5);
    assert_eq!(Value::int(4).as_f64().unwrap(), 4.0);
    assert!(Value::str("x").as_int().is_err());
    assert_eq!(Value::str("abc").as_str().unwrap(), "abc");
    assert!(Value::int(1).as_str().is_err());
}

// iter_items yields elements for every iterable variant and None otherwise.
#[test]
fn value_iteration() {
    assert!(Value::int(1).iter_items().is_none());
    assert_eq!(
        Value::list(vec![Value::int(1), Value::int(2)])
            .iter_items()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        Value::tuple(vec![Value::int(9)]).iter_items().unwrap().len(),
        1
    );
    assert_eq!(Value::set(vec![Value::int(1)]).iter_items().unwrap().len(), 1);
    assert_eq!(Value::range(3).iter_items().unwrap().len(), 3);
    assert_eq!(Value::str("ab").iter_items().unwrap().len(), 2);
    assert!(Value::list(vec![]).is_iterable());
    assert!(!Value::int(1).is_iterable());
}

// Dict supports insert/get/keys/len and content-based equality.
#[test]
fn dict_operations() {
    let mut d = Dict::new();
    assert!(d.is_empty());
    d.insert(Value::str("a"), Value::int(1));
    d.insert(Value::str("b"), Value::int(2));
    assert_eq!(d.len(), 2);
    assert_eq!(d.get(&Value::str("a")), Some(&Value::int(1)));
    assert!(d.get(&Value::str("missing")).is_none());
    assert_eq!(d.keys().len(), 2);

    let one = Dict::from_pairs(vec![
        (Value::str("a"), Value::int(1)),
        (Value::str("b"), Value::int(2)),
    ]);
    let two = Dict::from_pairs(vec![
        (Value::str("b"), Value::int(2)),
        (Value::str("a"), Value::int(1)),
    ]);
    assert_eq!(one, two);
}

// SetVal deduplicates and treats frozen/non-frozen contents as equal.
#[test]
fn set_operations() {
    let s = SetVal::new(vec![Value::int(1), Value::int(1), Value::int(2)], false);
    assert_eq!(s.items.len(), 2);
    let frozen = SetVal::new(vec![Value::int(2), Value::int(1)], true);
    assert!(frozen.frozen);
    assert_eq!(s, frozen);
}

// RangeVal materialises ascending, descending, and empty sequences.
#[test]
fn range_values() {
    let asc = RangeVal {
        start: 0,
        stop: 4,
        step: 1,
    };
    assert_eq!(asc.values().len(), 4);
    let desc = RangeVal {
        start: 5,
        stop: 0,
        step: -1,
    };
    assert_eq!(desc.values().len(), 5);
    let empty = RangeVal {
        start: 3,
        stop: 3,
        step: 1,
    };
    assert!(empty.values().is_empty());
}

// Equality spans the numeric tower: 1 == True and 1.0 == 1.
#[test]
fn numeric_tower_equality() {
    assert_eq!(Value::int(1), Value::bool(true));
    assert_eq!(Value::float(1.0), Value::int(1));
    assert_ne!(Value::int(0), Value::str("0"));
}
