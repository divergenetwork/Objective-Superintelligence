//! The order a decision's choices are put to an agent in.

use std::hash::{BuildHasher as _, Hasher as _};

use diverge_sdk::shared::containers::structured_decisions::Question;

/// The questions as one structured decision agent is asked them. The
/// rules:
///
/// 1. **A choice's options are put in a random order.** An agent
///    asked to pick one of a list leans toward the first it reads.
///    So no option is first for every agent: the order is drawn anew
///    for every agent asked and for every choice of the decision. A
///    voter's is drawn by the Vote tool, which shuffles the same way
///    when it hands the voter the decision.
/// 2. **A score's levels are never reordered.** A level is its
///    position: the first is the lowest, and each after it is the
///    next higher. They are sent as the decision lists them, lowest
///    first, always.
/// 3. **Nothing else changes.** The questions keep their own order,
///    and a `noul` has nothing to order.
/// 4. **The answers are not put back.** A choice is answered by its
///    options' values, a vote by one option's value, so an answer
///    reads the same whatever order its options were read in.
pub fn shuffled(questions: &[Question]) -> Vec<Question> {
    questions
        .iter()
        .cloned()
        .map(|mut question| {
            // Rule 1. Rule 2 is every other kind left as it is.
            if let Question::Choice { options, .. } = &mut question {
                shuffle(options);
            }
            question
        })
        .collect()
}

/// `items` in a random order, every order as likely as any other:
/// from the last place down, each place takes one of the items not
/// yet placed.
fn shuffle<T>(items: &mut [T]) {
    for last in (1..items.len()).rev() {
        let pick = (random() % (last as u64 + 1)) as usize;
        items.swap(last, pick);
    }
}

/// A random number. The standard library keys every new hasher at
/// random, so that a map's order cannot be predicted; a new hasher's
/// output with nothing hashed is that key, read as a number. It is
/// random enough to keep any one option from being first, which is
/// all it is used for, and it takes no crate.
fn random() -> u64 {
    std::collections::hash_map::RandomState::new().build_hasher().finish()
}
