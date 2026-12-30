use std::time::{Duration, Instant};

use atm_protocol::{HttpBody, PieceIndex};

use super::{KEPT_FOR, MOST_KEPT, PieceShelf};

fn body(byte: u8) -> HttpBody {
    HttpBody::new(vec![byte]).unwrap()
}

fn index(at: usize) -> PieceIndex {
    PieceIndex::new(at).unwrap()
}

#[test]
fn each_later_piece_is_taken_once_by_its_index_and_the_reply_goes_with_its_last() {
    let shelf = PieceShelf::default();
    let now = Instant::now();
    let key = shelf.keep(vec![body(1), body(2)], now);
    assert_eq!(shelf.take(key, index(0), now), None, "the first was sent");
    assert_eq!(shelf.take(key, index(3), now), None, "out of the reply");
    assert_eq!(shelf.take(key, index(2), now), Some(body(2)));
    assert_eq!(shelf.take(key, index(2), now), None, "taken already");
    assert_eq!(shelf.kept(), 1);
    assert_eq!(shelf.take(key, index(1), now), Some(body(1)));
    assert_eq!(shelf.kept(), 0);
}

#[test]
fn each_reply_has_a_key_of_its_own() {
    let shelf = PieceShelf::default();
    let now = Instant::now();
    let a = shelf.keep(vec![body(1)], now);
    let b = shelf.keep(vec![body(2)], now);
    assert_ne!(a, b);
    assert_eq!(shelf.take(b, index(1), now), Some(body(2)));
    assert_eq!(shelf.take(a, index(1), now), Some(body(1)));
}

#[test]
fn a_reply_is_kept_for_a_while_only() {
    let shelf = PieceShelf::default();
    let now = Instant::now();
    let key = shelf.keep(vec![body(1), body(2)], now);
    let within = now + KEPT_FOR.saturating_sub(Duration::from_secs(1));
    assert_eq!(shelf.take(key, index(1), within), Some(body(1)));
    assert_eq!(shelf.take(key, index(2), now + KEPT_FOR), None);
    assert_eq!(shelf.kept(), 0);
}

#[test]
fn only_the_newest_replies_are_kept() {
    let shelf = PieceShelf::default();
    let now = Instant::now();
    let keys: Vec<_> = (0..=MOST_KEPT)
        .map(|i| shelf.keep(vec![body(u8::try_from(i).unwrap())], now))
        .collect();
    assert_eq!(shelf.kept(), MOST_KEPT);
    assert_eq!(
        shelf.take(keys[0], index(1), now),
        None,
        "the oldest dropped"
    );
    assert_eq!(shelf.take(keys[MOST_KEPT], index(1), now), Some(body(4)));
}
