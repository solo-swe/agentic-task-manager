use serde_json::{Value, json};

use super::{ManualOrder, order_keeping_place, place_for};
use crate::Release;

fn releases(stored: Value) -> Vec<Release> {
    serde_json::from_value(stored).unwrap()
}

fn put_back(records: &[Release], at: usize) -> usize {
    let order = order_keeping_place(records, at);
    let mut rest = records.to_vec();
    rest.remove(at);
    place_for(&rest, Some(order))
}

#[test]
fn a_record_taken_out_and_made_again_goes_back_to_its_place() {
    let unordered = releases(json!([{"id": "1"}, {"id": "2"}, {"id": "3"}]));
    for at in 0..unordered.len() {
        assert_eq!(put_back(&unordered, at), at, "unordered, at {at}");
    }
    let mixed = releases(json!([
        {"id": "1", "manual_order": 0.5}, {"id": "2"}, {"id": "3", "manual_order": 1.5}
    ]));
    for at in 0..mixed.len() {
        assert_eq!(put_back(&mixed, at), at, "mixed, at {at}");
    }
    let one = releases(json!([{"id": "1"}]));
    assert_eq!(order_keeping_place(&one, 0), ManualOrder::new(-1.0));
    assert_eq!(put_back(&one, 0), 0);
}
