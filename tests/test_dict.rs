//! Port of `tests/test_dict.py`.

use pampy::builtins::sum_values;
use pampy::prelude::*;
use pampy::value::Value;
use pampy::{match_, match_dict, pargs, pdict, Result, UNDERSCORE};

#[test]
fn test_match_dict() {
    assert_eq!(
        match_dict(
            &pdict! {"a" => UNDERSCORE, "b" => 2},
            &pdict! {"a" => 1, "b" => 2}
        )
        .unwrap(),
        (true, vec![Value::int(1)])
    );
}

#[test]
fn test_match_dict_ordering() {
    for _ in 0..100 {
        assert_eq!(
            match_dict(
                &pdict! {"a" => UNDERSCORE, "b" => UNDERSCORE},
                &pdict! {"a" => 1, "b" => 2}
            )
            .unwrap(),
            (true, vec![Value::int(1), Value::int(2)])
        );
    }
}

#[test]
fn test_match_asymmetric() {
    assert_eq!(
        match_dict(
            &pdict! {"a" => UNDERSCORE, "b" => 2},
            &pdict! {"a" => 1, "b" => 2, "c" => 3}
        )
        .unwrap(),
        (true, vec![Value::int(1)])
    );
    assert_eq!(
        match_dict(
            &pdict! {"a" => UNDERSCORE, "b" => 2, "c" => 3},
            &pdict! {"a" => 1, "b" => 2}
        )
        .unwrap(),
        (false, vec![])
    );
}

#[test]
fn test_match_nested() {
    assert_eq!(
        match_dict(
            &pdict! {"a" => pdict!{"b" => UNDERSCORE}, "c" => UNDERSCORE},
            &pdict! {"a" => pdict!{"b" => 1}, "c" => 2}
        )
        .unwrap(),
        (true, vec![Value::int(1), Value::int(2)])
    );
}

#[test]
fn test_dog() {
    let pet = pdict! {"type" => "dog", "details" => pdict!{"age" => 3}};

    assert_eq!(
        match_(
            &pet,
            &pargs![
                pdict! {"details" => pdict!{"age" => UNDERSCORE}},
                lam("lambda age: age", 1, |args| Ok(args[0].clone())),
            ]
        )
        .unwrap(),
        Value::int(3)
    );
    assert_eq!(
        match_(
            &pet,
            &pargs![
                pdict! {UNDERSCORE => pdict!{"age" => UNDERSCORE}},
                lam("lambda a, b: (a, b)", 2, |args| Ok(Value::tuple(vec![
                    args[0].clone(),
                    args[1].clone()
                ]))),
            ]
        )
        .unwrap(),
        Value::tuple(vec![Value::str("details"), Value::int(3)])
    );
}

#[test]
fn test_exclude_previously_used_keys() {
    let x = pdict! {"a" => 1, "b" => 2};
    let expected = (
        true,
        vec![Value::int(1), Value::str("b"), Value::int(2)],
    );

    assert_eq!(
        match_dict(&pdict! {"a" => UNDERSCORE, UNDERSCORE => UNDERSCORE}, &x).unwrap(),
        expected
    );
    assert_eq!(
        match_dict(&pdict! {"a" => UNDERSCORE, UNDERSCORE => int_t()}, &x).unwrap(),
        expected
    );
    assert_eq!(
        match_dict(&pdict! {"a" => UNDERSCORE, UNDERSCORE => int_t()}, &x).unwrap(),
        expected
    );
}

#[test]
fn test_multi_underscore_ambiguous() {
    for _ in 0..20 {
        assert_eq!(
            match_dict(
                &pdict! {"a" => UNDERSCORE, UNDERSCORE => int_t()},
                &pdict! {"a" => 1, "b" => 2, "c" => 3}
            )
            .unwrap(),
            (true, vec![Value::int(1), Value::str("b"), Value::int(2)])
        );

        assert_eq!(
            match_dict(
                &pdict! {"type" => UNDERSCORE, UNDERSCORE => str_t()},
                &pdict! {
                    "type" => "pet",
                    "cat-name" => "bonney",
                    "info" => pdict!{"age" => 1}
                }
            )
            .unwrap(),
            (
                true,
                vec![
                    Value::str("pet"),
                    Value::str("cat-name"),
                    Value::str("bonney")
                ]
            )
        );
    }
}

#[test]
fn test_wild_dicts() {
    let data = vec![
        pdict! {"type" => "dog", "dog-name" => "fuffy", "info" => pdict!{"age" => 2}},
        pdict! {"type" => "pet", "dog-name" => "puffy", "info" => pdict!{"age" => 1}},
        pdict! {"type" => "cat", "cat-name" => "buffy", "cat-info" => pdict!{"age" => 3}},
    ];

    // I want the average age of a pet, but the data is inconsistent :/
    let ages: Vec<Value> = data
        .iter()
        .map(|row| -> Result<Value> {
            match_(
                row,
                &pargs![
                    pdict! {UNDERSCORE => pdict!{"age" => int_t()}},
                    lam("lambda field, age: age", 2, |args| Ok(args[1].clone())),
                ],
            )
        })
        .collect::<Result<Vec<Value>>>()
        .unwrap();
    let average_age = sum_values(&ages).unwrap().as_f64().unwrap() / ages.len() as f64;
    assert_eq!(average_age, (2.0 + 1.0 + 3.0) / 3.0);

    // I want al the names, but data is inconsistent!
    let names: Vec<Value> = data
        .iter()
        .map(|row| -> Result<Value> {
            match_(
                row,
                &pargs![
                    pdict! {"type" => UNDERSCORE, UNDERSCORE => str_t()},
                    lam("lambda type, name_field, name: name", 3, |args| Ok(
                        args[2].clone()
                    )),
                ],
            )
        })
        .collect::<Result<Vec<Value>>>()
        .unwrap();
    assert_eq!(
        names,
        vec![Value::str("fuffy"), Value::str("puffy"), Value::str("buffy")]
    );
}
