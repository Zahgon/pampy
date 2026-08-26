//! Port of `tests/test_typing.py`.

use pampy::function::{Param, PyFunc};
use pampy::prelude::*;
use pampy::typing_::{
    any, callable, dict, frozen_set, iterable, list, mapping, new_type, optional, set, tuple,
    type_of, union,
};
use pampy::value::Value;
use pampy::{match_value, plist, ptuple, TypeObj};

/// The module-level fixtures of `tests/test_typing.py`.
///
/// `NewType` objects compare by identity, so every test uses a single instance
/// of this struct - exactly like the Python module-level definitions.
#[allow(dead_code)]
struct Fixture {
    a: TypeObj,
    b: TypeObj,
    c: TypeObj,
    z: TypeObj,
    e: Value,
    lol: Value,
    kek: Value,
    cat: Value,
    double_kek: Value,
    composite_kek: Value,
    annotated: Value,
    big_annotated: Value,
    wrong_annotated: Value,
    not_annotated: Value,
}

fn fixture() -> Fixture {
    // class A: pass
    // class B(A): pass
    // class C(A): pass
    // class Z: pass
    let a = TypeObj::class("A");
    let b = TypeObj::subclass("B", vec![a.clone()]);
    let c = TypeObj::subclass("C", vec![a.clone()]);
    let z = TypeObj::class("Z");

    let e = new_type("E", Value::Type(b.clone()));
    let lol = new_type("lol", int_t());
    let kek = new_type("kek", lol.clone());
    let cat = new_type("cat", str_t());
    let double_kek = new_type("double_kek", tuple(vec![kek.clone(), kek.clone()]));
    let composite_kek = new_type("CKek", union(vec![cat.clone(), double_kek.clone()]));

    // def annotated(a: int) -> float: pass
    let annotated = Value::func(PyFunc::annotated(
        "annotated",
        vec![Param::annotated("a", int_t())],
        Some(float_t()),
        |_| Ok(Value::None),
    ));

    // def big_annotated(a: Tuple[int, float], b: str, c: E) -> double_kek: pass
    let big_annotated = Value::func(PyFunc::annotated(
        "big_annotated",
        vec![
            Param::annotated("a", tuple(vec![int_t(), float_t()])),
            Param::annotated("b", str_t()),
            Param::annotated("c", e.clone()),
        ],
        Some(double_kek.clone()),
        |_| Ok(Value::None),
    ));

    // def wrong_annotated(b: str) -> str: pass
    let wrong_annotated = Value::func(PyFunc::annotated(
        "wrong_annotated",
        vec![Param::annotated("b", str_t())],
        Some(str_t()),
        |_| Ok(Value::None),
    ));

    // def not_annotated(q): pass
    let not_annotated = Value::func(PyFunc::annotated(
        "not_annotated",
        vec![Param::new("q")],
        None,
        |_| Ok(Value::None),
    ));

    Fixture {
        a,
        b,
        c,
        z,
        e,
        lol,
        kek,
        cat,
        double_kek,
        composite_kek,
        annotated,
        big_annotated,
        wrong_annotated,
        not_annotated,
    }
}

#[test]
fn test_match_any() {
    assert_eq!(
        match_value(&any(), &Value::int(3)).unwrap(),
        (true, vec![Value::int(3)])
    );
    assert_eq!(
        match_value(&any(), &Value::str("ok")).unwrap(),
        (true, vec![Value::str("ok")])
    );
}

#[test]
fn test_match_union() {
    assert_eq!(
        match_value(&union(vec![int_t(), str_t()]), &Value::int(3)).unwrap(),
        (true, vec![Value::int(3)])
    );
    assert_eq!(
        match_value(&union(vec![int_t(), str_t()]), &Value::str("ok")).unwrap(),
        (true, vec![Value::str("ok")])
    );
    assert_eq!(
        match_value(
            &union(vec![int_t(), str_t(), float_t()]),
            &Value::float(5.25)
        )
        .unwrap(),
        (true, vec![Value::float(5.25)])
    );
    assert_eq!(
        match_value(&optional(int_t()), &Value::None).unwrap(),
        (true, vec![Value::None])
    );
    assert_eq!(
        match_value(&optional(int_t()), &Value::int(1)).unwrap(),
        (true, vec![Value::int(1)])
    );
    assert_eq!(
        match_value(&optional(int_t()), &Value::float(1.0)).unwrap(),
        (false, vec![])
    );
}

#[test]
fn test_match_newtype() {
    let fx = fixture();
    assert_eq!(
        match_value(&fx.lol, &Value::int(3)).unwrap(),
        (true, vec![Value::int(3)])
    );
    assert_eq!(
        match_value(&fx.kek, &Value::int(3)).unwrap(),
        (true, vec![Value::int(3)])
    );
    assert_eq!(
        match_value(&fx.double_kek, &ptuple![13, 37]).unwrap(),
        (true, vec![Value::int(13), Value::int(37)])
    );
    assert_eq!(
        match_value(&fx.composite_kek, &Value::str("Barsik")).unwrap(),
        (true, vec![Value::str("Barsik")])
    );
    assert_eq!(
        match_value(&fx.composite_kek, &ptuple![13, 37]).unwrap(),
        (true, vec![Value::int(13), Value::int(37)])
    );
}

#[test]
fn test_match_type() {
    let fx = fixture();
    let (a, b, c, z) = (
        Value::Type(fx.a.clone()),
        Value::Type(fx.b.clone()),
        Value::Type(fx.c.clone()),
        Value::Type(fx.z.clone()),
    );

    assert_eq!(
        match_value(&type_of(int_t()), &int_t()).unwrap(),
        (true, vec![int_t()])
    );
    assert_eq!(
        match_value(&type_of(int_t()), &Value::int(1)).unwrap(),
        (false, vec![])
    );
    assert_eq!(
        match_value(&type_of(fx.e.clone()), &Value::str("cat")).unwrap(),
        (false, vec![])
    );
    assert_eq!(
        match_value(&type_of(a.clone()), &Value::str("cat")).unwrap(),
        (false, vec![])
    );

    assert_eq!(
        match_value(&type_of(fx.lol.clone()), &int_t()).unwrap(),
        (true, vec![int_t()])
    );
    assert_eq!(
        match_value(&type_of(fx.kek.clone()), &int_t()).unwrap(),
        (true, vec![int_t()])
    );
    assert_eq!(
        match_value(&type_of(fx.kek.clone()), &str_t()).unwrap(),
        (false, vec![])
    );

    assert_eq!(
        match_value(&type_of(a.clone()), &a).unwrap(),
        (true, vec![a.clone()])
    );
    assert_eq!(
        match_value(&type_of(a.clone()), &b).unwrap(),
        (true, vec![b.clone()])
    );
    assert_eq!(
        match_value(&type_of(b.clone()), &c).unwrap(),
        (false, vec![])
    );
    assert_eq!(
        match_value(&type_of(fx.e.clone()), &b).unwrap(),
        (true, vec![b.clone()])
    );

    assert_eq!(
        match_value(&type_of(a.clone()), &fx.e).unwrap(),
        (true, vec![fx.e.clone()])
    );

    assert_eq!(
        match_value(&type_of(fx.e.clone()), &c).unwrap(),
        (false, vec![])
    );
    assert_eq!(
        match_value(&type_of(c.clone()), &a).unwrap(),
        (false, vec![])
    );

    assert_eq!(
        match_value(&type_of(any()), &a).unwrap(),
        (true, vec![a.clone()])
    );
    assert_eq!(
        match_value(&type_of(any()), &z).unwrap(),
        (true, vec![z.clone()])
    );
    assert_eq!(
        match_value(&type_of(any()), &int_t()).unwrap(),
        (true, vec![int_t()])
    );
}

#[test]
fn test_match_callable() {
    let fx = fixture();
    assert_eq!(
        match_value(&callable(vec![int_t()], float_t()), &fx.annotated).unwrap(),
        (true, vec![fx.annotated.clone()])
    );
    assert_eq!(
        match_value(
            &callable(
                vec![tuple(vec![int_t(), float_t()]), str_t(), fx.e.clone()],
                fx.double_kek.clone()
            ),
            &fx.big_annotated
        )
        .unwrap(),
        (true, vec![fx.big_annotated.clone()])
    );
    assert_eq!(
        match_value(&callable(vec![int_t()], float_t()), &fx.not_annotated).unwrap(),
        (false, vec![])
    );
    assert_eq!(
        match_value(&callable(vec![any()], any()), &fx.not_annotated).unwrap(),
        (true, vec![fx.not_annotated.clone()])
    );
    assert_eq!(
        match_value(&callable(vec![int_t()], float_t()), &fx.wrong_annotated).unwrap(),
        (false, vec![])
    );
}

#[test]
fn test_match_tuple() {
    let fx = fixture();
    let b = Value::Type(fx.b.clone());

    assert_eq!(
        match_value(&tuple(vec![int_t(), str_t()]), &ptuple![1, "a"]).unwrap(),
        (true, vec![Value::int(1), Value::str("a")])
    );
    assert_eq!(
        match_value(&tuple(vec![int_t(), str_t()]), &ptuple![1, 1]).unwrap(),
        (false, vec![])
    );

    let nested = |inner: Value| {
        tuple(vec![
            union(vec![int_t(), float_t()]),
            callable(vec![int_t()], float_t()),
            inner,
        ])
    };
    let with_e = || tuple(vec![str_t(), type_of(fx.e.clone())]);
    let with_a = || tuple(vec![str_t(), type_of(Value::Type(fx.a.clone()))]);

    assert_eq!(
        match_value(
            &nested(with_e()),
            &Value::tuple(vec![
                Value::float(1.0),
                fx.annotated.clone(),
                Value::tuple(vec![Value::str("ololo"), b.clone()])
            ])
        )
        .unwrap(),
        (
            true,
            vec![
                Value::float(1.0),
                fx.annotated.clone(),
                Value::str("ololo"),
                b.clone()
            ]
        )
    );
    assert_eq!(
        match_value(
            &nested(with_e()),
            &Value::tuple(vec![
                Value::float(1.0),
                Value::bool(false),
                Value::tuple(vec![Value::str("ololo"), b.clone()])
            ])
        )
        .unwrap(),
        (false, vec![])
    );
    assert_eq!(
        match_value(
            &nested(with_e()),
            &Value::tuple(vec![
                Value::str("kek"),
                fx.annotated.clone(),
                Value::tuple(vec![Value::str("ololo"), b.clone()])
            ])
        )
        .unwrap(),
        (false, vec![])
    );
    assert_eq!(
        match_value(
            &nested(with_e()),
            &Value::tuple(vec![
                Value::int(1),
                fx.annotated.clone(),
                Value::tuple(vec![Value::str("ololo"), b.clone(), Value::int(1488)])
            ])
        )
        .unwrap(),
        (false, vec![])
    );
    assert_eq!(
        match_value(
            &nested(with_a()),
            &Value::tuple(vec![
                Value::int(1),
                fx.annotated.clone(),
                Value::tuple(vec![Value::str("ololo"), fx.e.clone()])
            ])
        )
        .unwrap(),
        (
            true,
            vec![
                Value::int(1),
                fx.annotated.clone(),
                Value::str("ololo"),
                fx.e.clone()
            ]
        )
    );
}

#[test]
fn test_match_mapping() {
    let fx = fixture();
    let ab = || Value::dict(vec![(Value::str("a"), Value::int(1)), (Value::str("b"), Value::int(2))]);
    let ab_float = || {
        Value::dict(vec![
            (Value::str("a"), Value::float(1.0)),
            (Value::str("b"), Value::float(2.0)),
        ])
    };
    let numeric = || Value::dict(vec![(Value::int(1), Value::int(1)), (Value::int(2), Value::int(2))]);

    assert_eq!(
        match_value(&dict(str_t(), int_t()), &ab()).unwrap(),
        (true, vec![ab()])
    );
    assert_eq!(
        match_value(&mapping(str_t(), fx.lol.clone()), &ab()).unwrap(),
        (true, vec![ab()])
    );
    assert_eq!(
        match_value(&dict(str_t(), fx.lol.clone()), &ab()).unwrap(),
        (true, vec![ab()])
    );
    assert_eq!(
        match_value(&dict(str_t(), int_t()), &ab_float()).unwrap(),
        (false, vec![])
    );
    assert_eq!(
        match_value(&dict(str_t(), int_t()), &numeric()).unwrap(),
        (false, vec![])
    );
    assert_eq!(
        match_value(&mapping(str_t(), int_t()), &numeric()).unwrap(),
        (false, vec![])
    );
    assert_eq!(
        match_value(&dict(union(vec![str_t(), int_t()]), int_t()), &numeric()).unwrap(),
        (true, vec![numeric()])
    );
    assert_eq!(
        match_value(
            &dict(union(vec![str_t(), fx.lol.clone()]), int_t()),
            &numeric()
        )
        .unwrap(),
        (true, vec![numeric()])
    );

    let annotated_map = || {
        Value::dict(vec![
            (Value::str("a"), fx.annotated.clone()),
            (Value::str("b"), fx.annotated.clone()),
        ])
    };
    assert_eq!(
        match_value(
            &dict(str_t(), callable(vec![int_t()], float_t())),
            &annotated_map()
        )
        .unwrap(),
        (true, vec![annotated_map()])
    );
}

#[test]
fn test_match_iterable() {
    let fx = fixture();

    assert_eq!(
        match_value(&list(int_t()), &plist![1, 2, 3]).unwrap(),
        (true, vec![plist![1, 2, 3]])
    );
    assert_eq!(
        match_value(&list(int_t()), &Value::range(10)).unwrap(),
        (false, vec![])
    );
    assert_eq!(
        match_value(&iterable(int_t()), &plist![1, 2, 3]).unwrap(),
        (true, vec![plist![1, 2, 3]])
    );
    assert_eq!(
        match_value(&iterable(int_t()), &Value::range(10)).unwrap(),
        (true, vec![Value::range(10)])
    );
    assert_eq!(
        match_value(&list(fx.lol.clone()), &plist![1, 2, 3]).unwrap(),
        (true, vec![plist![1, 2, 3]])
    );
    assert_eq!(
        match_value(&list(str_t()), &plist![1, 2, 3]).unwrap(),
        (false, vec![])
    );
    assert_eq!(
        match_value(&iterable(str_t()), &plist![1, 2, 3]).unwrap(),
        (false, vec![])
    );

    let a_vals = Value::list(vec![
        Value::instance(&fx.b, vec![]),
        Value::instance(&fx.c, vec![]),
        Value::instance(&fx.b, vec![]),
    ]);
    assert_eq!(
        match_value(&list(Value::Type(fx.a.clone())), &a_vals).unwrap(),
        (true, vec![a_vals.clone()])
    );
    assert_eq!(
        match_value(&list(str_t()), &plist!["lol", "kek"]).unwrap(),
        (true, vec![plist!["lol", "kek"]])
    );
    assert_eq!(
        match_value(&list(union(vec![str_t(), int_t()])), &plist!["lol", "kek"]).unwrap(),
        (true, vec![plist!["lol", "kek"]])
    );
    assert_eq!(
        match_value(&list(union(vec![str_t(), int_t()])), &plist![1, 2, 3]).unwrap(),
        (true, vec![plist![1, 2, 3]])
    );
    assert_eq!(
        match_value(
            &list(int_t()),
            &Value::set(vec![Value::int(1), Value::int(2), Value::int(3)])
        )
        .unwrap(),
        (false, vec![])
    );
    assert_eq!(
        match_value(
            &set(int_t()),
            &Value::set(vec![Value::int(1), Value::int(2), Value::int(3)])
        )
        .unwrap(),
        (
            true,
            vec![Value::set(vec![Value::int(1), Value::int(2), Value::int(3)])]
        )
    );
    assert_eq!(
        match_value(
            &frozen_set(int_t()),
            &Value::frozenset(vec![Value::int(1), Value::int(2), Value::int(3)])
        )
        .unwrap(),
        (
            true,
            vec![Value::frozenset(vec![
                Value::int(1),
                Value::int(2),
                Value::int(3)
            ])]
        )
    );
}
