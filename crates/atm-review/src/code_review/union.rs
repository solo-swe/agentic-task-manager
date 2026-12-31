use atm_common::review::{ChainId, CommentId};

use super::{Chain, CodeReview, Comment};

fn same_comment(one: &Comment, other: &Comment) -> bool {
    one.at == other.at
        && one.content.author == other.content.author
        && one.content.body == other.content.body
}

fn number_of(id: &str) -> u32 {
    id.get(1..).and_then(|n| n.parse().ok()).unwrap_or(0)
}

struct FreeIds {
    chains: u32,
    comments: u32,
}

impl FreeIds {
    fn of(review: &CodeReview) -> Self {
        let chains = review.chains.iter().map(|c| number_of(&c.id.0)).max();
        let comments = review
            .chains
            .iter()
            .flat_map(Chain::comments)
            .map(|c| number_of(&c.content.id.0))
            .max();
        Self {
            chains: chains.unwrap_or(0) + 1,
            comments: comments.unwrap_or(0) + 1,
        }
    }

    fn chain(&mut self) -> ChainId {
        let id = ChainId(format!("t{}", self.chains));
        self.chains += 1;
        id
    }

    fn comment(&mut self, comment: &Comment) -> Comment {
        let mut renumbered = comment.clone();
        renumbered.content.id = CommentId(format!("c{}", self.comments));
        self.comments += 1;
        renumbered
    }
}

impl CodeReview {
    /// `other`'s comments, chains and rounds this review hasn't, added to it (ADR-022: what is only ever added to
    /// merges as a union): a comment is the same when its author, time and words are; one of `other`'s whose ID this
    /// review holds already gets the next free one, and so does a chain. What this review has stays as it is. How
    /// many comments and rounds it gained.
    pub fn unite(&mut self, other: &CodeReview) -> usize {
        let mut free = FreeIds::of(self);
        let mut gained = 0;
        for round in other.rounds.iter().skip(self.rounds.len()) {
            self.rounds.push(round.clone());
            gained += 1;
        }
        for theirs in &other.chains {
            let ours = self
                .chains
                .iter_mut()
                .find(|ours| same_comment(&ours.first, &theirs.first));
            let Some(ours) = ours else {
                if self.rounds.get(theirs.place.made_in.index()).is_none() {
                    continue;
                }
                let mut added = theirs.clone();
                added.id = free.chain();
                added.first = free.comment(&theirs.first);
                added.replies = theirs.replies.iter().map(|r| free.comment(r)).collect();
                gained += 1 + added.replies.len();
                self.chains.push(added);
                continue;
            };
            for reply in &theirs.replies {
                if ours.replies.iter().any(|r| same_comment(r, reply)) {
                    continue;
                }
                ours.replies.push(free.comment(reply));
                gained += 1;
            }
            ours.replies.sort_by_key(|r| r.at);
            if ours.resolution.is_none() {
                ours.resolution.clone_from(&theirs.resolution);
            }
        }
        if gained > 0 && other.data.updated > self.data.updated {
            self.data.updated = other.data.updated;
        }
        gained
    }
}

#[cfg(test)]
mod tests;
