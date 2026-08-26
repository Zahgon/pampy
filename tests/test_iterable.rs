//! Port of `tests/test_iterable.py`.
//!
//! The Python suite swaps `self.mi` for a tuple-converting wrapper and re-runs
//! every other test method (`test_match_iterable_with_tuples`). Here each test
//! body is a free function parameterised on `mi`, and the sweep calls them all.

use pampy::prelude::*;
use pampy::value::Value;
use pampy::{match_iterable, plist, Result, HEAD, TAIL, UNDERSCORE};

type Mi = fn(&Value, &Value) -> Result<(bool, Vec<Value>)>;

/// `self.mi = pampy.match_iterable`
fn mi_plain(patterns: &Value, values: &Value) -> Result<(bool, Vec<Value>)> {
    match_iterable(patterns, values)
}

/// ```python
/// def convert_to_tuples(patterns, values):
///     patterns = tuple(patterns) if isinstance(patterns, Iterable) else patterns
///     values = tuple(values) if isinstance(values, Iterable) else values
///     return pampy.match_iterable(patterns, values)
/// ```
fn mi_tuples(patterns: &Value, values: &Value) -> Result<(bool, Vec<Value>)> {
    match_iterable(&as_tuple(patterns), &as_tuple(values))
}

fn as_tuple(value: &Value) -> Value {
    match value.iter_items() {
        Some(items) => Value::tuple(items),
        None => value.clone(),
    }
}

fn match_iterable_body(mi: Mi) {
    assert_eq!(
        mi(&plist![1, 2, 3], &plist![1, 2, 3]).unwrap(),
        (true, vec![])
    );
    assert_eq!(
        mi(&plist![str_t(), str_t()], &plist!["hello", "world"]).unwrap(),
        (true, vec![Value::str("hello"), Value::str("world")])
    );
    assert_eq!(mi(&plist![1, 2], &plist![1, 3]).unwrap(), (false, vec![]));

    assert_eq!(mi(&plist![1, 2], &plist![1]).unwrap(), (false, vec![]));
}

fn match_iterable_with_a_value_body(mi: Mi) {
    assert_eq!(mi(&plist![1, 2], &Value::int(33)).unwrap(), (false, vec![]));
    assert_eq!(mi(&Value::int(33), &plist![1, 2]).unwrap(), (false, vec![]));
}

fn match_iterable_underscore_body(mi: Mi) {
    assert_eq!(
        mi(&plist![1, UNDERSCORE, 3], &plist![1, 2, 3]).unwrap(),
        (true, vec![Value::int(2)])
    );
    assert_eq!(
        mi(&plist![1, UNDERSCORE, UNDERSCORE], &plist![1, 2, 3]).unwrap(),
        (true, vec![Value::int(2), Value::int(3)])
    );
    assert_eq!(
        mi(&plist![UNDERSCORE, 2, UNDERSCORE], &plist![1, 2, 3]).unwrap(),
        (true, vec![Value::int(1), Value::int(3)])
    );
}

fn match_iterable_pattern_longer_than_var_body(mi: Mi) {
    assert_eq!(
        mi(
            &plist![UNDERSCORE, UNDERSCORE, UNDERSCORE],
            &plist![1, 2]
        )
        .unwrap(),
        (false, vec![])
    );
    assert_eq!(
        mi(&plist![UNDERSCORE, 2, UNDERSCORE], &plist![1, 2]).unwrap(),
        (false, vec![])
    );
}

fn match_iterable_nested_body(mi: Mi) {
    assert_eq!(
        mi(&plist![1, plist![2, 3]], &plist![1, plist![2, 3]]).unwrap(),
        (true, vec![])
    );
    assert_eq!(
        mi(&plist![1, plist![2, UNDERSCORE]], &plist![1, plist![2, 3]]).unwrap(),
        (true, vec![Value::int(3)])
    );
    assert_eq!(
        mi(
            &plist![1, plist![2, UNDERSCORE], UNDERSCORE],
            &plist![1, plist![2, 3], 4]
        )
        .unwrap(),
        (true, vec![Value::int(3), Value::int(4)])
    );
    assert_eq!(
        mi(
            &plist![
                1,
                plist![2, plist![UNDERSCORE, 4], UNDERSCORE],
                UNDERSCORE
            ],
            &plist![1, plist![2, plist![3, 4], 5], 6]
        )
        .unwrap(),
        (true, vec![Value::int(3), Value::int(5), Value::int(6)])
    );
}

fn match_iterable_basic_head_body(mi: Mi) {
    assert_eq!(
        mi(&plist![HEAD], &plist![1]).unwrap(),
        (true, vec![Value::int(1)])
    );
    assert_eq!(mi(&plist![HEAD], &plist![]).unwrap(), (false, vec![]));
}

fn match_iterable_head_body(mi: Mi) {
    assert_eq!(
        mi(&plist![HEAD, 2], &plist![1, 2]).unwrap(),
        (true, vec![Value::int(1)])
    );
    assert_eq!(
        mi(&plist![HEAD, UNDERSCORE], &plist![1, 2]).unwrap(),
        (true, vec![Value::int(1), Value::int(2)])
    );
}

fn match_iterable_tail_body(mi: Mi) {
    assert_eq!(
        mi(&plist![TAIL], &plist![1, 2, 3]).unwrap(),
        (true, vec![plist![1, 2, 3]])
    );
    assert_eq!(
        mi(&plist![UNDERSCORE, TAIL], &plist![1, 2, 3]).unwrap(),
        (true, vec![Value::int(1), plist![2, 3]])
    );
    assert_eq!(
        mi(&plist![UNDERSCORE, UNDERSCORE, TAIL], &plist![1, 2, 3]).unwrap(),
        (true, vec![Value::int(1), Value::int(2), plist![3]])
    );

    assert_eq!(
        mi(&plist![UNDERSCORE, TAIL], &plist![1]).unwrap(),
        (true, vec![Value::int(1), plist![]])
    );
    assert_eq!(
        mi(&plist![UNDERSCORE, TAIL], &plist![1, 2]).unwrap(),
        (true, vec![Value::int(1), plist![2]])
    );
    assert_eq!(
        mi(&plist![UNDERSCORE, UNDERSCORE, TAIL], &plist![1, 2]).unwrap(),
        (true, vec![Value::int(1), Value::int(2), plist![]])
    );
}

fn match_iterable_head_tail_body(mi: Mi) {
    assert_eq!(
        mi(&plist![HEAD, TAIL], &plist![1, 2, 3]).unwrap(),
        (true, vec![Value::int(1), plist![2, 3]])
    );
    assert_eq!(
        mi(&plist![HEAD, TAIL], &plist![1]).unwrap(),
        (true, vec![Value::int(1), plist![]])
    );
    assert_eq!(mi(&plist![HEAD, TAIL], &plist![]).unwrap(), (false, vec![]));
}

fn match_iterable_head_should_be_in_first_position_body(mi: Mi) {
    assert!(mi(&plist![1, HEAD], &plist![1, 2])
        .unwrap_err()
        .is_match_error());

    assert!(mi(&plist![1, HEAD, 3], &plist![1, 2, 3])
        .unwrap_err()
        .is_match_error());
}

fn match_iterable_tail_should_be_in_last_position_body(mi: Mi) {
    assert!(mi(&plist![1, TAIL, 3], &plist![1, 2, 3])
        .unwrap_err()
        .is_match_error());

    assert!(mi(&plist![TAIL, 2], &plist![1, 2, 3])
        .unwrap_err()
        .is_match_error());
}

/// Every test body, in the order `dir(self)` would yield them.
const BODIES: &[fn(Mi)] = &[
    match_iterable_body,
    match_iterable_basic_head_body,
    match_iterable_head_body,
    match_iterable_head_should_be_in_first_position_body,
    match_iterable_head_tail_body,
    match_iterable_nested_body,
    match_iterable_pattern_longer_than_var_body,
    match_iterable_tail_body,
    match_iterable_tail_should_be_in_last_position_body,
    match_iterable_underscore_body,
    match_iterable_with_a_value_body,
];

#[test]
fn test_match_iterable() {
    match_iterable_body(mi_plain);
}

#[test]
fn test_match_iterable_with_a_value() {
    match_iterable_with_a_value_body(mi_plain);
}

#[test]
fn test_match_iterable_underscore() {
    match_iterable_underscore_body(mi_plain);
}

#[test]
fn test_match_iterable_pattern_longer_than_var() {
    match_iterable_pattern_longer_than_var_body(mi_plain);
}

#[test]
fn test_match_iterable_nested() {
    match_iterable_nested_body(mi_plain);
}

#[test]
fn test_match_iterable_basic_head() {
    match_iterable_basic_head_body(mi_plain);
}

#[test]
fn test_match_iterable_head() {
    match_iterable_head_body(mi_plain);
}

#[test]
fn test_match_iterable_tail() {
    match_iterable_tail_body(mi_plain);
}

#[test]
fn test_match_iterable_head_tail() {
    match_iterable_head_tail_body(mi_plain);
}

#[test]
fn test_match_iterable_head_should_be_in_first_position() {
    match_iterable_head_should_be_in_first_position_body(mi_plain);
}

#[test]
fn test_match_iterable_tail_should_be_in_last_position() {
    match_iterable_tail_should_be_in_last_position_body(mi_plain);
}

#[test]
fn test_match_iterable_with_tuples() {
    for body in BODIES {
        body(mi_tuples);
    }
}
