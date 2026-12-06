//! The order a decision's choices are put to an agent in.

use diverge_sdk::shared::containers::structured_decisions::Question;

use crate::random::random;

/// The questions as one voter reads them. The rules:
///
/// 1. **A choice's options are put in a random order.** An agent
///    asked to pick one of a list leans toward the first it reads.
///    So no option is first for every voter: the order is drawn anew
///    each time `get` hands a decision over, and for every choice of
///    the decision.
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
