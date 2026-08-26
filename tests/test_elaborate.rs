//! Port of `tests/test_elaborate.py`.

use std::cell::RefCell;
use std::rc::Rc;

use pampy::builtins::{call_value, sum_values};
use pampy::datetime::DateTime;
use pampy::prelude::*;
use pampy::typing_::{new_type, tuple as tuple_type, union};
use pampy::value::Value;
use pampy::{match_, pargs, pdict, plist, ptuple, Result, REST, TAIL, UNDERSCORE};

// ---------------------------------------------------------------- fibonacci

fn fib(n: &Value) -> Result<Value> {
    match_(
        n,
        &pargs![
            1,
            1,
            2,
            1,
            UNDERSCORE,
            lam("lambda x: fib(x - 1) + fib(x - 2)", 1, |args| {
                let x = args[0].as_int()?;
                Ok(Value::int(
                    fib(&Value::int(x - 1))?.as_int()? + fib(&Value::int(x - 2))?.as_int()?,
                ))
            }),
        ],
    )
}

#[test]
fn test_fibonacci() {
    assert_eq!(fib(&Value::int(1)).unwrap(), Value::int(1));
    assert_eq!(fib(&Value::int(7)).unwrap(), Value::int(13));
}

// ------------------------------------------------------------------- slide1

#[test]
fn test_slide1() {
    let input = plist![1, 2, 3];
    let pattern = plist![1, UNDERSCORE, 3];
    let action = lam(r#"lambda x: "it's {}".format(x)"#, 1, |args| {
        Ok(Value::string(format!("it's {}", args[0])))
    });
    assert_eq!(
        match_(&input, &pargs![pattern, action]).unwrap(),
        Value::str("it's 2")
    );
}

// ------------------------------------------------------------------- parser

fn parser(exp: &Value) -> Result<Value> {
    match_(
        exp,
        &pargs![
            3,
            "the integer 3",
            float_t(),
            "any float number",
            int_t(),
            "any integer",
            "ciao",
            "the string ciao",
            dict_t(),
            "any dictionary",
            str_t(),
            "any string",
            ptuple![int_t(), int_t()],
            "a tuple made of two ints",
            plist![1],
            "the list [1]",
            plist![1, 2, 3],
            "the list [1, 2, 3]",
            plist![1, UNDERSCORE, 3],
            "the list [1, _, 3]",
            ptuple![str_t(), str_t()],
            lam(r#"lambda a, b: "%s %s" % (a, b)"#, 2, |args| Ok(Value::string(
                format!("{} {}", args[0], args[1])
            ))),
            plist![1, 2, UNDERSCORE],
            lam(r#"lambda x: "the list [1, 2, _]""#, 1, |_| Ok(Value::str(
                "the list [1, 2, _]"
            ))),
            plist![1, 2, 4],
            "the list [1, 2, 4]", // this can never be matched
            plist![1, plist![2, UNDERSCORE], UNDERSCORE],
            lam(
                r#"lambda a, b: "[1, [2, %s], %s]" % (a, b)"#,
                2,
                |args| Ok(Value::string(format!("[1, [2, {}], {}]", args[0], args[1])))
            ),
        ],
    )
}

#[test]
fn test_parser() {
    assert_eq!(parser(&Value::int(3)).unwrap(), Value::str("the integer 3"));
    assert_eq!(parser(&Value::int(5)).unwrap(), Value::str("any integer"));
    assert_eq!(
        parser(&Value::str("ciao")).unwrap(),
        Value::str("the string ciao")
    );
    assert_eq!(parser(&Value::str("x")).unwrap(), Value::str("any string"));
    assert_eq!(
        parser(&pdict! {"a" => 1}).unwrap(),
        Value::str("any dictionary")
    );
    assert_eq!(parser(&plist![1]).unwrap(), Value::str("the list [1]"));
    assert_eq!(
        parser(&plist![1, 2, 3]).unwrap(),
        Value::str("the list [1, 2, 3]")
    );
    assert_eq!(
        parser(&plist![1, 2, 4]).unwrap(),
        Value::str("the list [1, 2, _]")
    );
    assert_eq!(
        parser(&plist![1, 3, 3]).unwrap(),
        Value::str("the list [1, _, 3]")
    );
    assert_eq!(
        parser(&ptuple!["hello", "world"]).unwrap(),
        Value::str("hello world")
    );
    assert_eq!(
        parser(&plist![1, plist![2, 3], 4]).unwrap(),
        Value::str("[1, [2, 3], 4]")
    );
}

// --------------------------------------------------------------------- lisp

/// A Lisp interpreter in 5 lines
fn lisp(exp: &Value) -> Result<Value> {
    match_(
        exp,
        &pargs![
            int_t(),
            lam("lambda x: x", 1, |args| Ok(args[0].clone())),
            callable_fn(),
            lam("lambda x: x", 1, |args| Ok(args[0].clone())),
            ptuple![callable_fn(), REST],
            lam("lambda f, rest: f(*map(lisp, rest))", 2, |args| {
                let rest = args[1].iter_items().unwrap_or_default();
                let mapped: Vec<Value> = rest.iter().map(lisp).collect::<Result<Vec<Value>>>()?;
                call_value(&args[0], &mapped)
            }),
            tuple_t(),
            lam("lambda t: list(map(lisp, t))", 1, |args| {
                let items = args[0].iter_items().unwrap_or_default();
                Ok(Value::list(
                    items.iter().map(lisp).collect::<Result<Vec<Value>>>()?,
                ))
            }),
        ],
    )
}

#[test]
fn test_lisp() {
    let plus = lam("lambda a, b: a + b", 2, |args| {
        Ok(Value::int(args[0].as_int()? + args[1].as_int()?))
    });
    let minus = lam("lambda a, b: a - b", 2, |args| {
        Ok(Value::int(args[0].as_int()? - args[1].as_int()?))
    });

    assert_eq!(
        lisp(&Value::tuple(vec![plus.clone(), Value::int(1), Value::int(2)])).unwrap(),
        Value::int(3)
    );
    assert_eq!(
        lisp(&Value::tuple(vec![
            plus.clone(),
            Value::int(1),
            Value::tuple(vec![minus, Value::int(4), Value::int(2)])
        ]))
        .unwrap(),
        Value::int(3)
    );
    assert_eq!(
        lisp(&Value::tuple(vec![
            pampy::builtins::reduce(),
            plus.clone(),
            ptuple![1, 2, 3]
        ]))
        .unwrap(),
        Value::int(6)
    );
    assert_eq!(
        lisp(&Value::tuple(vec![
            pampy::builtins::reduce(),
            plus,
            Value::tuple(vec![pampy::builtins::range(), Value::int(10)])
        ]))
        .unwrap(),
        Value::int(45)
    );
}

// -------------------------------------------------------------------- myzip

fn myzip(a: &Value, b: &Value) -> Result<Value> {
    match_(
        &Value::tuple(vec![a.clone(), b.clone()]),
        &pargs![
            ptuple![plist![], plist![]],
            plist![],
            ptuple![
                plist![UNDERSCORE, TAIL],
                plist![UNDERSCORE, TAIL]
            ],
            lam(
                "lambda ha, ta, hb, tb: [(ha, hb)] + myzip(ta, tb)",
                4,
                |args| {
                    let mut out =
                        vec![Value::tuple(vec![args[0].clone(), args[2].clone()])];
                    out.extend(
                        myzip(&args[1], &args[3])?
                            .iter_items()
                            .unwrap_or_default(),
                    );
                    Ok(Value::list(out))
                }
            ),
        ],
    )
}

#[test]
fn test_myzip() {
    assert_eq!(
        myzip(&plist![1, 2, 3], &plist![4, 5, 6]).unwrap(),
        Value::list(vec![ptuple![1, 4], ptuple![2, 5], ptuple![3, 6]])
    );
    assert_eq!(
        myzip(&Value::range(5), &Value::range(5)).unwrap(),
        Value::list(
            (0..5)
                .map(|i| ptuple![i, i])
                .collect::<Vec<Value>>()
        )
    );
}

// --------------------------------------------------------------- lambda cond

#[test]
fn test_lambda_cond() {
    let cond = || {
        lam("lambda x: x < 10", 1, |args| {
            Ok(Value::bool(args[0].as_int()? < 10))
        })
    };
    assert_eq!(
        match_(
            &Value::int(3),
            &pargs![cond(), "action", UNDERSCORE, "else"]
        )
        .unwrap(),
        Value::str("action")
    );
    assert_eq!(
        match_(
            &Value::int(11),
            &pargs![cond(), "action1", UNDERSCORE, "else"]
        )
        .unwrap(),
        Value::str("else")
    );
}

#[test]
fn test_lambda_cond_arg_passing() {
    let f = |x: &Value| -> Result<Value> {
        match_(
            x,
            &pargs![
                lam("lambda x: x % 2 == 0", 1, |args| Ok(Value::bool(
                    args[0].as_int()? % 2 == 0
                ))),
                lam(r#"lambda x: "even %d" % x"#, 1, |args| Ok(Value::string(
                    format!("even {}", args[0].as_int()?)
                ))),
                lam("lambda x: x % 2 != 0", 1, |args| Ok(Value::bool(
                    args[0].as_int()? % 2 != 0
                ))),
                lam(r#"lambda x: "odd %d" % x"#, 1, |args| Ok(Value::string(
                    format!("odd {}", args[0].as_int()?)
                ))),
            ],
        )
    };

    assert_eq!(f(&Value::int(3)).unwrap(), Value::str("odd 3"));
    assert_eq!(f(&Value::int(18)).unwrap(), Value::str("even 18"));
    assert_eq!(f(&Value::int(18)).unwrap(), Value::str("even 18"));
}

// ------------------------------------------------------------------ animals

#[test]
fn test_animals() {
    let pets = vec![
        pdict! {"type" => "dog", "pet-details" => pdict!{"name" => "carl", "cuteness" => 4}},
        pdict! {"type" => "dog", "pet-details" => pdict!{"name" => "john", "cuteness" => 3}},
        pdict! {"type" => "cat", "pet-details" => pdict!{"name" => "fuffy", "cuty" => 4.6}},
        pdict! {"type" => "cat", "cat-details" => pdict!{"name" => "bonney", "cuty" => 7}},
    ];

    let cutenesses: Rc<RefCell<Vec<Value>>> = Rc::new(RefCell::new(Vec::new()));

    let append = |sink: Rc<RefCell<Vec<Value>>>| {
        lam("lambda key, x: cutenesses.append(x)", 2, move |args| {
            sink.borrow_mut().push(args[1].clone());
            Ok(Value::None)
        })
    };

    for pet in &pets {
        match_(
            pet,
            &pargs![
                pdict! {UNDERSCORE => pdict!{"cuteness" => UNDERSCORE}},
                append(Rc::clone(&cutenesses)),
                pdict! {UNDERSCORE => pdict!{"cuty" => UNDERSCORE}},
                append(Rc::clone(&cutenesses)),
            ],
        )
        .unwrap();
    }

    let collected = cutenesses.borrow().clone();
    let avg_cuteness_pampy =
        sum_values(&collected).unwrap().as_f64().unwrap() / collected.len() as f64;
    assert_eq!(avg_cuteness_pampy, (4.0 + 3.0 + 4.6 + 7.0) / 4.0);
}

// ----------------------------------------------------------- advanced lambda

/// ```python
/// def either(pattern1, pattern2):
///     """Matches values satisfying pattern1 OR pattern2"""
///     def repack(*args):
///         return True, list(args)
///     def f(var):
///         return match(var, pattern1, repack, pattern2, repack, _, (False, []))
///     return f
/// ```
fn either(pattern1: Value, pattern2: Value) -> Value {
    lam("def f(var): ...", 1, move |args| {
        let repack = lam_varargs("def repack(*args): return True, list(args)", |a| {
            Ok(Value::tuple(vec![
                Value::bool(true),
                Value::list(a.to_vec()),
            ]))
        });
        match_(
            &args[0],
            &pargs![
                pattern1.clone(),
                repack.clone(),
                pattern2.clone(),
                repack,
                UNDERSCORE,
                Value::tuple(vec![Value::bool(false), Value::list(vec![])]),
            ],
        )
    })
}

/// ```python
/// def datetime_p(year, month, day, hour=0, minute=0, second=0):
///     """Matches a datetime with these values"""
/// ```
fn datetime_p(patterns: [Value; 6]) -> Value {
    lam("def f(var: datetime): ...", 1, move |args| {
        let no_match = || Ok(Value::tuple(vec![Value::bool(false), Value::list(vec![])]));
        let Value::DateTime(var) = &args[0] else {
            return no_match();
        };
        let actuals = [
            var.year,
            var.month,
            var.day,
            var.hour,
            var.minute,
            var.second,
        ];
        let mut extracted: Vec<Value> = Vec::new();
        for (pattern, actual) in patterns.iter().zip(actuals) {
            if matches!(pattern, Value::Underscore) {
                extracted.push(Value::int(actual));
            } else if *pattern != Value::int(actual) {
                return no_match();
            }
        }
        Ok(Value::tuple(vec![
            Value::bool(true),
            Value::list(extracted),
        ]))
    })
}

fn datetime_p3(year: Value, month: Value, day: Value) -> Value {
    datetime_p([
        year,
        month,
        day,
        Value::int(0),
        Value::int(0),
        Value::int(0),
    ])
}

#[test]
fn test_advanced_lambda() {
    assert_eq!(
        match_(
            &Value::str("str"),
            &pargs![either(int_t(), str_t()), "success"]
        )
        .unwrap(),
        Value::str("success")
    );

    let test = |var: &Value| -> Result<Value> {
        match_(
            var,
            &pargs![
                datetime_p3(Value::int(2018), Value::int(12), Value::int(23)),
                "full match",
                datetime_p3(Value::int(2018), UNDERSCORE, UNDERSCORE),
                lam(r#"lambda month, day: f'{month}/{day} in 2018'"#, 2, |a| {
                    Ok(Value::string(format!("{}/{} in 2018", a[0], a[1])))
                }),
                datetime_p([UNDERSCORE; 6]),
                "any datetime",
                UNDERSCORE,
                "not a datetime",
            ],
        )
    };

    assert_eq!(
        test(&Value::DateTime(DateTime::ymd(2018, 12, 23).unwrap())).unwrap(),
        Value::str("full match")
    );
    assert_eq!(
        test(&Value::DateTime(DateTime::ymd(2018, 1, 2).unwrap())).unwrap(),
        Value::str("1/2 in 2018")
    );
    assert_eq!(
        test(&Value::DateTime(
            DateTime::new(2017, 1, 2, 3, 4, 5, 0).unwrap()
        ))
        .unwrap(),
        Value::str("any datetime")
    );
    assert_eq!(
        test(&Value::int(11)).unwrap(),
        Value::str("not a datetime")
    );
}

// ----------------------------------------------------------- typing example

#[test]
fn test_typing_example() {
    let timestamp = new_type("timestamp", union(vec![float_t(), int_t()]));
    let day_tuple = tuple_type(vec![int_t(), int_t(), int_t()]);
    let dt_tuple = tuple_type(vec![
        int_t(),
        int_t(),
        int_t(),
        int_t(),
        int_t(),
        int_t(),
    ]);

    /// ```python
    /// def datetime_p(patterns: List[str]):
    ///     def f(dt: str):
    ///         for pattern in patterns:
    ///             try:
    ///                 return True, [datetime.strptime(dt, pattern)]
    ///             except Exception:
    ///                 continue
    ///         else:
    ///             return False, []
    ///     return f
    /// ```
    fn datetime_parser(patterns: Vec<String>) -> Value {
        lam("def f(dt: str): ...", 1, move |args| {
            for pattern in &patterns {
                let parsed = args[0]
                    .as_str()
                    .and_then(|text| DateTime::strptime(text, pattern));
                if let Ok(dt) = parsed {
                    return Ok(Value::tuple(vec![
                        Value::bool(true),
                        Value::list(vec![Value::DateTime(dt)]),
                    ]));
                }
            }
            Ok(Value::tuple(vec![Value::bool(false), Value::list(vec![])]))
        })
    }

    let to_datetime = |dt: &Value| -> Result<Value> {
        match_(
            dt,
            &pargs![
                timestamp.clone(),
                lam("lambda x: datetime.fromtimestamp(x)", 1, |a| Ok(
                    Value::DateTime(DateTime::from_timestamp(a[0].as_f64()?)?)
                )),
                union(vec![day_tuple.clone(), dt_tuple.clone()]),
                lam_varargs("lambda *x: datetime(*x)", |a| call_value(&datetime_t(), a)),
                datetime_parser(vec![
                    "%Y-%m-%d".to_string(),
                    "%Y-%m-%d %H:%M:%S".to_string(),
                ]),
                lam("lambda x: x", 1, |a| Ok(a[0].clone())),
                UNDERSCORE,
                Value::None,
            ],
        )
    };

    let key_date_tuple = ptuple![2018, 1, 1];
    let detailed_key_date_tuple = ptuple![2018, 1, 1, 12, 5, 6];
    let key_date = DateTime::ymd(2018, 1, 1).unwrap();
    let detailed_key_date = DateTime::new(2018, 1, 1, 12, 5, 6, 0).unwrap();

    assert_eq!(
        to_datetime(&key_date_tuple).unwrap(),
        Value::DateTime(key_date)
    );
    assert_eq!(
        to_datetime(&detailed_key_date_tuple).unwrap(),
        Value::DateTime(detailed_key_date)
    );

    let key_date_ts = key_date.timestamp();
    let detailed_key_date_ts = detailed_key_date.timestamp() as i64;
    assert_eq!(
        to_datetime(&Value::float(key_date_ts)).unwrap(),
        Value::DateTime(key_date)
    );
    assert_eq!(
        to_datetime(&Value::int(detailed_key_date_ts)).unwrap(),
        Value::DateTime(detailed_key_date)
    );

    let key_date_ts_str_a = key_date.strftime("%Y-%m-%d");
    let key_date_ts_str_f = key_date.strftime("%Y-%m-%d %H:%M:%S");
    let key_date_ts_str_w = key_date.strftime("%m-%Y-%d");
    assert_eq!(
        to_datetime(&Value::string(key_date_ts_str_a)).unwrap(),
        Value::DateTime(key_date)
    );
    assert_eq!(
        to_datetime(&Value::string(key_date_ts_str_f)).unwrap(),
        Value::DateTime(key_date)
    );
    assert_eq!(
        to_datetime(&Value::string(key_date_ts_str_w)).unwrap(),
        Value::None
    );

    let detailed_key_date_ts_str = detailed_key_date.strftime("%Y-%m-%d %H:%M:%S");
    assert_eq!(
        to_datetime(&Value::string(detailed_key_date_ts_str)).unwrap(),
        Value::DateTime(detailed_key_date)
    );

    assert_eq!(
        to_datetime(&Value::set(vec![
            Value::int(2018),
            Value::int(1),
            Value::int(1)
        ]))
        .unwrap(),
        Value::None
    );
}
