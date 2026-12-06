//! What one agent made of a decision.

use diverge_sdk::shared::containers::structured_decisions::Answer;
use indexmap::IndexMap;

/// What one agent made of a decision: its answers, or that it gave
/// none.
///
/// A failure says nothing more, by design: the agent refused the
/// decision, could not be reached, never took it up, or went idle
/// without answering, and to the average these are one thing: an
/// agent with no answer to weigh.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// The agent's answers, each by its question's id, as the agent
    /// gave them: probabilities, with no `choice` and no `score`.
    /// Nothing is checked against the questions here: the average
    /// does that.
    Answer(IndexMap<String, Answer>),
    /// The agent gave no answer.
    Failure,
}
