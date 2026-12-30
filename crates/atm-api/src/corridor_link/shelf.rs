use std::sync::Mutex;
use std::time::{Duration, Instant};

use atm_protocol::{HttpBody, PieceIndex, ReplyKey};

const KEPT_FOR: Duration = Duration::from_secs(120);
const MOST_KEPT: usize = 4;

/// The later pieces of the replies sent in pieces, kept for their callers to fetch (ATM-1411): each reply until its
/// last piece is taken, for `KEPT_FOR` at most, and only the `MOST_KEPT` newest, so what it holds stays bounded.
#[derive(Default)]
pub(crate) struct PieceShelf {
    kept: Mutex<ShelfContents>,
}

#[derive(Default)]
struct ShelfContents {
    next: u64,
    replies: Vec<ShelvedReply>,
}

struct ShelvedReply {
    key: ReplyKey,
    pieces: Vec<Option<HttpBody>>,
    at: Instant,
}

impl ShelfContents {
    fn drop_expired(&mut self, now: Instant) {
        self.replies
            .retain(|r| now.saturating_duration_since(r.at) < KEPT_FOR);
    }
}

impl PieceShelf {
    /// `later`, a reply's pieces after its first, kept under the key returned.
    pub(crate) fn keep(&self, later: Vec<HttpBody>, now: Instant) -> ReplyKey {
        let mut kept = self
            .kept
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        kept.drop_expired(now);
        while kept.replies.len() >= MOST_KEPT {
            kept.replies.remove(0);
        }
        let key = ReplyKey::new(kept.next);
        kept.next += 1;
        let pieces = std::iter::once(None)
            .chain(later.into_iter().map(Some))
            .collect();
        kept.replies.push(ShelvedReply {
            key,
            pieces,
            at: now,
        });
        key
    }

    /// The piece `index` of the reply kept under `key`, once: none when it was taken, is out of the reply, or the
    /// reply is no longer kept.
    pub(crate) fn take(&self, key: ReplyKey, index: PieceIndex, now: Instant) -> Option<HttpBody> {
        let mut kept = self
            .kept
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        kept.drop_expired(now);
        let at = kept.replies.iter().position(|r| r.key == key)?;
        let piece = kept.replies[at].pieces.get_mut(index.get())?.take()?;
        if kept.replies[at].pieces.iter().all(Option::is_none) {
            kept.replies.remove(at);
        }
        Some(piece)
    }

    #[cfg(test)]
    fn kept(&self) -> usize {
        self.kept
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .replies
            .len()
    }
}

#[cfg(test)]
mod tests;
