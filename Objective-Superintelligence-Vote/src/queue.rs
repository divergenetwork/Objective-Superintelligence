//! The voter's queue: the decisions waiting for its vote.
//!
//! One list, behind one lock. A decision is in it from the API's
//! request that puts it there until its vote, or until that request is
//! let go of. The rules:
//!
//! 1. **A decision is in the queue only while its request waits.**
//!    Each holds where its vote is handed, and a request let go of has
//!    dropped the other end. Every reading and writing of the queue
//!    begins by taking such decisions out, so none is ever read or
//!    voted on, and nothing has to be told that a request ended.
//! 2. **A decision is read once.** [`next`](Queue::next) hands the
//!    voter its oldest unread decision and marks it read. It stays, for
//!    the voter's vote to find.
//! 3. **A decision is voted on once**, in one step under the lock:
//!    [`vote`](Queue::vote) finds it, holds the vote to its questions,
//!    takes it out and hands the vote over. A vote that does not answer
//!    the questions leaves it where it is.
//! 4. **An id is one decision's while it is in the queue**: a random
//!    32-bit number, drawn again where it is in use, written as eight
//!    lowercase hex digits.
//! 5. **Nothing is kept.** The queue ends with the program, as does
//!    every request that waits.

use std::sync::Arc;

use diverge_sdk::shared::containers::structured_decisions::{Answer, Question};
use indexmap::IndexMap;
use rmcp::model::ContentBlock;
use tokio::sync::{Mutex, oneshot};

use crate::failure::Failure;
use crate::random::random;

/// The voter's answers to one decision, each by its question's id.
pub type Answers = IndexMap<String, Answer>;

/// What the voter is asked.
#[derive(Debug)]
pub struct Decision {
    /// What is being decided on: the prompt every question is about.
    pub content: Vec<ContentBlock>,
    /// The questions, each with its own id.
    pub questions: Vec<Question>,
}

/// One decision in the queue.
struct Entry {
    id: String,
    decision: Arc<Decision>,
    read: bool,
    vote: oneshot::Sender<Answers>,
}

/// The queue, oldest first.
#[derive(Default)]
pub struct Queue {
    entries: Mutex<Vec<Entry>>,
}

/// The entries whose request still waits, and no other: rule 1.
fn open(entries: &mut Vec<Entry>) -> &mut Vec<Entry> {
    entries.retain(|entry| !entry.vote.is_closed());
    entries
}

impl Queue {
    /// Put a decision last in the queue; where its vote arrives.
    /// Dropping that takes the decision out: rule 1.
    pub async fn put(&self, decision: Decision) -> oneshot::Receiver<Answers> {
        let (vote, voted) = oneshot::channel();
        let mut entries = self.entries.lock().await;
        let entries = open(&mut entries);
        // Rule 4: the low 32 bits of a random number.
        let id = loop {
            let id = format!("{:08x}", random() as u32);
            if !entries.iter().any(|entry| entry.id == id) {
                break id;
            }
        };
        entries.push(Entry { id, decision: Arc::new(decision), read: false, vote });
        voted
    }

    /// The oldest unread decision and its id, marked read; or none:
    /// rule 2.
    pub async fn next(&self) -> Option<(String, Arc<Decision>)> {
        let mut entries = self.entries.lock().await;
        let entry = open(&mut entries).iter_mut().find(|entry| !entry.read)?;
        entry.read = true;
        Some((entry.id.clone(), Arc::clone(&entry.decision)))
    }

    /// The vote on the decision `id`, made by `answers` from its
    /// questions: rule 3. A decision that is not in the queue, or whose
    /// request is let go of as the vote is handed over, is
    /// [`Failure::NoDecision`].
    pub async fn vote(&self, id: &str, answers: impl FnOnce(&[Question]) -> Result<Answers, Failure>) -> Result<(), Failure> {
        let closed = || Failure::NoDecision(id.to_owned());
        let mut entries = self.entries.lock().await;
        let entries = open(&mut entries);
        let position = entries.iter().position(|entry| entry.id == id).ok_or_else(closed)?;
        let answers = answers(&entries[position].decision.questions)?;
        entries.remove(position).vote.send(answers).map_err(|_| closed())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decision(text: &str) -> Decision {
        Decision { content: vec![ContentBlock::text(text)], questions: Vec::new() }
    }

    fn text(decision: &Decision) -> &str {
        &decision.content[0].as_text().expect("text").text
    }

    fn any(_: &[Question]) -> Result<Answers, Failure> {
        Ok(Answers::new())
    }

    /// Rules 2 and 3: oldest first, each once, voted on in any order.
    #[tokio::test]
    async fn read_once_in_order_and_voted_on_once() {
        let queue = Queue::default();
        let (first, second) = (queue.put(decision("a")).await, queue.put(decision("b")).await);
        let (a, read) = queue.next().await.expect("a");
        assert_eq!(text(&read), "a");
        let (b, read) = queue.next().await.expect("b");
        assert_eq!(text(&read), "b");
        assert!(queue.next().await.is_none());
        assert!(a != b && a.len() == 8);
        queue.vote(&b, any).await.expect("b's vote");
        queue.vote(&a, any).await.expect("a's vote");
        assert!(first.await.is_ok() && second.await.is_ok());
        assert!(matches!(queue.vote(&a, any).await, Err(Failure::NoDecision(id)) if id == a));
    }

    /// Rule 3: a vote that is not one leaves the decision open.
    #[tokio::test]
    async fn a_bad_vote_can_be_made_again() {
        let queue = Queue::default();
        let voted = queue.put(decision("a")).await;
        let (id, _) = queue.next().await.expect("a");
        assert!(matches!(queue.vote(&id, |_| Err(Failure::Vote("no".into()))).await, Err(Failure::Vote(_))));
        queue.vote(&id, any).await.expect("the vote again");
        assert!(voted.await.is_ok());
    }

    /// Rule 1: a request let go of takes its decision with it, read or
    /// not, and no other.
    #[tokio::test]
    async fn letting_go_takes_the_decision_out() {
        let queue = Queue::default();
        let gone = queue.put(decision("a")).await;
        let (id, _) = queue.next().await.expect("a");
        let unread = queue.put(decision("b")).await;
        let _kept = queue.put(decision("c")).await;
        drop((gone, unread));
        assert!(matches!(queue.vote(&id, any).await, Err(Failure::NoDecision(_))));
        assert_eq!(text(&queue.next().await.expect("c").1), "c");
        assert_eq!(queue.entries.lock().await.len(), 1);
    }
}
