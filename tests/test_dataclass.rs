//! Port of `tests/test_dataclass.py`.

use pampy::prelude::*;
use pampy::value::Value;
use pampy::{match_, pargs, Result, TypeObj, UNDERSCORE};

#[test]
fn test_dataclasses() {
    // @dataclass
    // class Point:
    //     x: float
    //     y: float
    let point_cls = TypeObj::dataclass("Point", &["x", "y"]);
    let point = |x: Value, y: Value| Value::dataclass(&point_cls, vec![x, y]);

    let f = |x: &Value| -> Result<Value> {
        match_(
            x,
            &pargs![
                point(Value::int(1), Value::int(2)),
                "1",
                point(UNDERSCORE, Value::int(2)),
                str_t(),
                point(Value::int(1), UNDERSCORE),
                str_t(),
                point(UNDERSCORE, UNDERSCORE),
                lam("lambda a, b: str(a + b)", 2, |args| Ok(Value::string(
                    (args[0].as_int()? + args[1].as_int()?).to_string()
                ))),
            ],
        )
    };

    assert_eq!(
        f(&point(Value::int(1), Value::int(2))).unwrap(),
        Value::str("1")
    );
    assert_eq!(
        f(&point(Value::int(2), Value::int(2))).unwrap(),
        Value::str("2")
    );
    assert_eq!(
        f(&point(Value::int(1), Value::int(3))).unwrap(),
        Value::str("3")
    );
    assert_eq!(
        f(&point(Value::int(2), Value::int(3))).unwrap(),
        Value::str("5")
    );
}

#[test]
fn test_different_dataclasses() {
    // @dataclass
    // class Cat:
    //     name: str
    //     chassed_squirels: int
    let cat_cls = TypeObj::dataclass("Cat", &["name", "chassed_squirels"]);
    // @dataclass
    // class Dog:
    //     name: str
    //     chassed_cats: int
    let dog_cls = TypeObj::dataclass("Dog", &["name", "chassed_cats"]);

    let cat = |name: Value, n: Value| Value::dataclass(&cat_cls, vec![name, n]);
    let dog = |name: Value, n: Value| Value::dataclass(&dog_cls, vec![name, n]);

    let what_is = |x: &Value| -> Result<Value> {
        match_(
            x,
            &pargs![
                dog(UNDERSCORE, Value::int(0)),
                "good boy",
                dog(UNDERSCORE, UNDERSCORE),
                "doggy!",
                cat(UNDERSCORE, Value::int(0)),
                "tommy?",
                cat(UNDERSCORE, UNDERSCORE),
                "a cat",
            ],
        )
    };

    assert_eq!(
        what_is(&cat(Value::str("cat"), Value::int(0))).unwrap(),
        Value::str("tommy?")
    );
    assert_eq!(
        what_is(&cat(Value::str("cat"), Value::int(1))).unwrap(),
        Value::str("a cat")
    );
    assert_eq!(
        what_is(&dog(Value::str(""), Value::int(0))).unwrap(),
        Value::str("good boy")
    );
    assert_eq!(
        what_is(&dog(Value::str(""), Value::int(1))).unwrap(),
        Value::str("doggy!")
    );
}
