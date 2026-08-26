//! Port of `tests/test_basic.py`.

use std::rc::Rc;

use pampy::builtins::truthy;
use pampy::prelude::*;
use pampy::value::Value;
use pampy::{
    match_, match_default, match_strict, match_value, pargs, plist, Result, TypeObj, UNDERSCORE,
};

fn match_value_bool(pat: Value, var: Value) -> bool {
    match_value(&pat, &var).unwrap().0
}

#[test]
fn test_match_value() {
    assert!(match_value_bool(Value::int(3), Value::int(3)));
    assert!(match_value_bool(int_t(), Value::int(3)));
    assert!(match_value_bool(Value::str("ok"), Value::str("ok")));
    assert!(match_value_bool(str_t(), Value::str("ok")));
    assert!(match_value_bool(UNDERSCORE, Value::str("ok")));
    assert!(match_value_bool(UNDERSCORE, Value::int(3)));
    assert!(match_value_bool(UNDERSCORE, Value::float(3.3)));
    assert!(match_value_bool(Value::bool(true), Value::bool(true)));
    assert!(match_value_bool(Value::bool(false), Value::bool(false)));
    assert!(!match_value_bool(Value::int(1), Value::int(3)));
}

#[test]
fn test_match_value_none() {
    assert_eq!(
        match_value(&Value::None, &Value::None).unwrap(),
        (true, vec![])
    );
}

#[test]
fn test_match_none() {
    assert_eq!(
        match_(
            &Value::None,
            &pargs![Value::None, "None", UNDERSCORE, "else"]
        )
        .unwrap(),
        Value::str("None")
    );
}

#[test]
fn test_equality_comparison_should_be_strict() {
    assert_eq!(
        match_value(&Value::int(1), &Value::bool(true)).unwrap(),
        (false, vec![])
    );
    assert_eq!(
        match_value(&Value::int(0), &Value::bool(false)).unwrap(),
        (false, vec![])
    );
    assert_eq!(
        match_value(&Value::float(1.0), &Value::int(1)).unwrap(),
        (false, vec![])
    );
    assert_eq!(
        match_value(&Value::float(0.0), &Value::int(0)).unwrap(),
        (false, vec![])
    );
    assert_eq!(
        match_value(&Value::float(1.0), &Value::int(1)).unwrap(),
        (false, vec![])
    );
}

#[test]
fn test_match_value_is_vs_equal() {
    let a = Value::string("x".repeat(1_000_000));
    let b = Value::string("x".repeat(1_000_000));
    assert_eq!(a, b);
    // `self.assertFalse(a is b)` - two distinct allocations.
    let is_same = match (&a, &b) {
        (Value::Str(x), Value::Str(y)) => Rc::ptr_eq(x, y),
        _ => false,
    };
    assert!(!is_same);
    assert_eq!(match_value(&a, &b).unwrap(), (true, vec![]));
    assert_eq!(
        match_(&a, &pargs![b.clone(), true]).unwrap(),
        Value::bool(true)
    );
}

#[test]
fn test_match_value_var_extraction() {
    assert_eq!(
        match_value(&Value::int(3), &Value::int(3)).unwrap(),
        (true, vec![])
    );
    assert_eq!(
        match_value(&UNDERSCORE, &Value::int(3)).unwrap(),
        (true, vec![Value::int(3)])
    );
    assert_eq!(
        match_value(&UNDERSCORE, &Value::str("ok")).unwrap(),
        (true, vec![Value::str("ok")])
    );
}

#[test]
fn test_match_value_callable_pattern() {
    let nullary = lam("lambda: True", 0, |_| Ok(Value::bool(true)));
    assert_eq!(
        match_value(&Value::int(3), &nullary).unwrap(),
        (false, vec![])
    );

    let func = lam("lambda x: True", 1, |_| Ok(Value::bool(true)));
    assert_eq!(
        match_value(&callable_fn(), &func).unwrap(),
        (true, vec![func.clone()])
    );
}

fn mylen(l: &Value) -> Result<Value> {
    match_(
        l,
        &pargs![
            plist![],
            0,
            plist![pampy::HEAD, pampy::TAIL],
            lam("lambda head, tail: 1 + mylen(tail)", 2, |args| Ok(
                Value::int(1 + mylen(&args[1])?.as_int()?)
            )),
        ],
    )
}

#[test]
fn test_match_mylen() {
    assert_eq!(mylen(&plist![]).unwrap(), Value::int(0));
    assert_eq!(mylen(&plist![1]).unwrap(), Value::int(1));
    assert_eq!(mylen(&plist![1, 2, 3]).unwrap(), Value::int(3));
}

#[test]
fn test_match() {
    assert!(truthy(&match_(&Value::int(3), &pargs![3, true]).unwrap()));
    assert!(truthy(
        &match_(&Value::int(3), &pargs![UNDERSCORE, true]).unwrap()
    ));
    assert!(truthy(
        &match_(
            &Value::int(3),
            &pargs![1, false, 2, false, UNDERSCORE, true]
        )
        .unwrap()
    ));

    assert!(truthy(
        &match_(
            &plist![1, 2],
            &pargs![plist![1], false, plist![1, 2], true]
        )
        .unwrap()
    ));
}

#[test]
fn test_match_strict_raises() {
    let err = match_(&Value::int(3), &pargs![2, true]).unwrap_err();
    assert!(err.is_match_error());
}

#[test]
fn test_match_not_strict_returns_false() {
    assert!(!truthy(
        &match_strict(&Value::int(3), &pargs![2, true], false).unwrap()
    ));
}

#[test]
fn test_match_default() {
    assert!(!truthy(
        &match_default(&Value::int(3), &pargs![2, true], Value::bool(false)).unwrap()
    ));
    assert_eq!(
        match_default(&Value::int(3), &pargs![2, true], Value::int(6)).unwrap(),
        Value::int(6)
    );
}

#[test]
fn test_match_arguments_passing() {
    let identity = || lam("lambda x: x", 1, |args| Ok(args[0].clone()));
    assert_eq!(
        match_(
            &plist![1, 2, 3],
            &pargs![plist![1, UNDERSCORE, 3], identity()]
        )
        .unwrap(),
        Value::int(2)
    );
    assert_eq!(
        match_(&plist![1, 2, 3], &pargs![plist![1, 2, 3], identity()]).unwrap(),
        plist![1, 2, 3]
    );
}

#[test]
fn test_match_action_can_be_empty_list() {
    assert_eq!(
        match_(&Value::bool(true), &pargs![true, plist![]]).unwrap(),
        plist![]
    );
}

#[test]
fn test_match_raise_lambda_error() {
    let err = match_(
        &plist![1, 2, 3],
        &pargs![
            plist![1, UNDERSCORE, 3],
            // `lambda: "xxxxx {}".format()` - takes no arguments, so calling it
            // with the extracted `2` raises a TypeError, which pampy converts
            // into a MatchError quoting the lambda's source.
            lam(r#"lambda: "xxxxx {}".format()"#, 0, |_| Ok(Value::str(
                "xxxxx "
            ))),
        ],
    )
    .unwrap_err();
    assert!(err.is_match_error());
    assert!(err.message().contains("lambda"));
    assert!(err.message().contains("xxxxx"));
}

#[test]
fn test_match_class_hierarchy() {
    let pet = TypeObj::class("Pet");
    let dog = TypeObj::subclass("Dog", vec![pet.clone()]);
    let cat = TypeObj::subclass("Cat", vec![pet.clone()]);
    let hamster = TypeObj::subclass("Hamster", vec![pet.clone()]);

    let what_is = |x: &Value| -> Result<Value> {
        match_(
            x,
            &pargs![
                Value::Type(dog.clone()),
                "dog",
                Value::Type(cat.clone()),
                "cat",
                Value::Type(pet.clone()),
                "any other pet",
                UNDERSCORE,
                "this is not a pet at all",
            ],
        )
    };

    assert_eq!(
        what_is(&Value::instance(&cat, vec![])).unwrap(),
        Value::str("cat")
    );
    assert_eq!(
        what_is(&Value::instance(&dog, vec![])).unwrap(),
        Value::str("dog")
    );
    assert_eq!(
        what_is(&Value::instance(&hamster, vec![])).unwrap(),
        Value::str("any other pet")
    );
    assert_eq!(
        what_is(&Value::instance(&pet, vec![])).unwrap(),
        Value::str("any other pet")
    );
    assert_eq!(
        what_is(&Value::bool(true)).unwrap(),
        Value::str("this is not a pet at all")
    );
}

#[test]
fn test_regex_groups() {
    let what_is = |pet: &Value| -> Result<Value> {
        match_(
            pet,
            &pargs![
                Value::regex(r"(\w+)-(\w+)-cat$").unwrap(),
                lam("lambda name, my: 'cat '+name", 2, |args| Ok(Value::string(
                    format!("cat {}", args[0].as_str()?)
                ))),
                Value::regex(r"(\w+)-(\w+)-dog$").unwrap(),
                lam("lambda name, my: 'dog '+name", 2, |args| Ok(Value::string(
                    format!("dog {}", args[0].as_str()?)
                ))),
                UNDERSCORE,
                "something else",
            ],
        )
    };

    assert_eq!(
        what_is(&Value::str("fuffy-my-dog")).unwrap(),
        Value::str("dog fuffy")
    );
    assert_eq!(
        what_is(&Value::str("puffy-her-dog")).unwrap(),
        Value::str("dog puffy")
    );
    assert_eq!(
        what_is(&Value::str("carla-your-cat")).unwrap(),
        Value::str("cat carla")
    );
    assert_eq!(
        what_is(&Value::str("roger-my-hamster")).unwrap(),
        Value::str("something else")
    );
}

#[test]
fn test_regex_no_group() {
    let what_is = |pet: &Value| -> Result<Value> {
        match_(
            pet,
            &pargs![
                Value::regex(r"fuffy-cat$").unwrap(),
                lam("lambda x: 'fuffy-cat'", 1, |_| Ok(Value::str("fuffy-cat"))),
                UNDERSCORE,
                "something else",
            ],
        )
    };

    assert_eq!(
        what_is(&Value::str("my-fuffy-cat")).unwrap(),
        Value::str("fuffy-cat")
    );
}

#[test]
fn test_match_enum() {
    let color = TypeObj::enum_class("Color");
    let red = Value::enum_member(&color, "RED", Value::int(1));
    let green = Value::enum_member(&color, "GREEN", Value::int(2));
    let blue = Value::enum_member(&color, "BLUE", Value::int(3));

    assert_eq!(
        match_(
            &red,
            &pargs![
                blue.clone(),
                "blue",
                red.clone(),
                "red",
                UNDERSCORE,
                "else"
            ]
        )
        .unwrap(),
        Value::str("red")
    );
    assert_eq!(
        match_(
            &red,
            &pargs![
                blue.clone(),
                "blue",
                green.clone(),
                "green",
                UNDERSCORE,
                "else"
            ]
        )
        .unwrap(),
        Value::str("else")
    );
    assert_eq!(
        match_(
            &Value::int(1),
            &pargs![blue, "blue", green, "green", UNDERSCORE, "else"]
        )
        .unwrap(),
        Value::str("else")
    );
}
