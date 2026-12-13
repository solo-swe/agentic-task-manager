//! Stretches of time: their union, one less another, the time covered and the gaps.

use super::{Interval, clip, covered, gaps, median, merge, subtract};

/// Stretches as the tests write them, `(start, end)`
fn spans(list: &[(i64, i64)]) -> Vec<Interval> {
    list.iter()
        .map(|&(start, end)| Interval { start, end })
        .collect()
}

#[test]
fn a_union_is_sorted_and_disjoint_touching_ones_joined_and_empty_ones_left_out() {
    let cases = [
        (spans(&[]), spans(&[])),
        (spans(&[(5, 5), (7, 6)]), spans(&[])),
        (spans(&[(10, 20), (0, 5)]), spans(&[(0, 5), (10, 20)])),
        (spans(&[(0, 5), (5, 8)]), spans(&[(0, 8)])),
        (spans(&[(0, 10), (2, 4), (8, 12)]), spans(&[(0, 12)])),
    ];
    for (given, union) in cases {
        assert_eq!(merge(&given), union, "{given:?}");
    }
}

#[test]
fn one_less_another_leaves_what_no_cut_covers() {
    let cases = [
        (spans(&[(0, 10)]), spans(&[]), spans(&[(0, 10)])),
        // A cut before or after: nothing taken
        (
            spans(&[(5, 10)]),
            spans(&[(0, 5), (10, 12)]),
            spans(&[(5, 10)]),
        ),
        // A cut in the middle: two pieces
        (
            spans(&[(0, 10)]),
            spans(&[(3, 5)]),
            spans(&[(0, 3), (5, 10)]),
        ),
        // Cuts at each end and between
        (
            spans(&[(0, 10)]),
            spans(&[(0, 2), (4, 6), (8, 10)]),
            spans(&[(2, 4), (6, 8)]),
        ),
        // A cut over all of it: nothing left
        (spans(&[(2, 4)]), spans(&[(0, 10)]), spans(&[])),
        (
            spans(&[(0, 4), (6, 10)]),
            spans(&[(3, 7)]),
            spans(&[(0, 3), (7, 10)]),
        ),
    ];
    for (a, b, left) in cases {
        assert_eq!(subtract(&a, &b), left, "{a:?} - {b:?}");
    }
}

#[test]
fn the_time_covered_is_within_the_window_only() {
    let list = spans(&[(0, 10), (20, 30), (40, 50)]);
    assert_eq!(clip(&list, 5, 25), spans(&[(5, 10), (20, 25)]));
    assert_eq!(covered(&list, 5, 25), 10);
    assert_eq!(covered(&list, 10, 20), 0);
}

#[test]
fn the_gaps_are_those_at_least_as_long_as_asked_within_the_window() {
    let cases = [
        (spans(&[]), 1, spans(&[(0, 100)])),
        // One before the window is passed over, one after it ends the look
        (
            spans(&[(-20, -10), (40, 60), (150, 160)]),
            1,
            spans(&[(0, 40), (60, 100)]),
        ),
        // A gap shorter than asked isn't one
        (spans(&[(5, 50), (52, 100)]), 10, spans(&[])),
        (spans(&[(5, 50), (52, 90)]), 10, spans(&[(90, 100)])),
        // Covering the window's end: nothing after it
        (spans(&[(30, 200)]), 1, spans(&[(0, 30)])),
    ];
    for (list, min, expected) in cases {
        assert_eq!(gaps(&list, 0, 100, min), expected, "{list:?} {min}");
    }
}

#[test]
fn the_median_is_the_middle_value_or_the_mean_of_the_middle_two() {
    assert_eq!(median(&[]), None);
    assert_eq!(median(&[3.0, 1.0, 2.0]), Some(2.0));
    assert_eq!(median(&[4.0, 1.0, 3.0, 2.0]), Some(2.5));
}
