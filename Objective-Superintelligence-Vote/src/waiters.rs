//! The votes awaited: where each vote is handed to the API's request
//! that waits for it.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use diverge_sdk::shared::containers::structured_decisions::Answer;
use indexmap::IndexMap;
use tokio::sync::{Mutex, oneshot};

/// A voter's answers to one decision, each by its question's id.
pub type Answers = IndexMap<String, Answer>;

/// The votes awaited: for each entry an API request waits on, where
/// its vote is handed. The `vote` tool hands; the request that put the
/// entry in its voter's queue waits. The rules:
///
/// 1. **One waiter to an entry.** [`wait`](Self::wait) registers where
///    the vote on an entry will arrive, and refuses an entry another
///    waiter is registered on already: the request then draws another
///    id.
/// 2. **A vote is handed once, in one step.** [`hand`](Self::hand)
///    takes the waiter out and hands it the vote under the lock. A
///    waiter that [`leave`](Self::leave)s is therefore either gone
///    before the vote is handed, and the vote finds nobody, or finds
///    the vote already in hand.
/// 3. **Leaving lets go of the hand.** A waiter left without a vote
///    finds its channel closed and empty: nothing will arrive.
#[derive(Default)]
pub struct Waiters {
    held: Mutex<HashMap<u32, oneshot::Sender<Answers>>>,
}

impl Waiters {
    /// Wait for the vote on `entry`: where it will arrive; or none,
    /// where a waiter is registered on it already (rule 1).
    pub async fn wait(&self, entry: u32) -> Option<oneshot::Receiver<Answers>> {
        let mut held = self.held.lock().await;
        match held.entry(entry) {
            Entry::Occupied(_) => None,
            Entry::Vacant(vacant) => {
                let (hand, vote) = oneshot::channel();
                vacant.insert(hand);
                Some(vote)
            }
        }
    }

    /// Hand the vote on `entry` to whoever waits for it; whether anyone
    /// did. The lock is held until the vote is handed (rule 2).
    pub async fn hand(&self, entry: u32, answers: Answers) -> bool {
        let mut held = self.held.lock().await;
        match held.remove(&entry) {
            Some(hand) => hand.send(answers).is_ok(),
            None => false,
        }
    }

    /// Wait for the vote on `entry` no longer (rule 3).
    pub async fn leave(&self, entry: u32) {
        self.held.lock().await.remove(&entry);
    }
}
