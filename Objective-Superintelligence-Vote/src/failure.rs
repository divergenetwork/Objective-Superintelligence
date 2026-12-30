//! Why a tool call did not do what it was asked.

use std::fmt;

/// A tool call's failure, said to the caller as the tool's error
/// result.
#[derive(Debug)]
pub enum Failure {
    /// The tool's parameters are not what it takes.
    Parameters(String),
    /// The decision could not be written out for the voter.
    Unwritable(String),
    /// The caller is not the agent whose tool this is, so it has no
    /// queue to read and nothing to vote on.
    NoQueue,
    /// The queue has no decision by this id: it never had one, or the
    /// decision closed, or the vote on it is already in.
    NoDecision(String),
    /// The vote does not answer the decision's questions, each once
    /// and each by its kind.
    Vote(String),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::Parameters(why) => write!(f, "the parameters are not what this tool takes: {why}"),
            Failure::Unwritable(why) => write!(f, "the decision could not be written out: {why}"),
            Failure::NoQueue => write!(f, "this queue is another agent's: only the agent whose tool this is may use it"),
            Failure::NoDecision(id) => write!(f, "you have no open decision {id}: it closed, or your vote on it is already in"),
            Failure::Vote(why) => write!(f, "the vote was not taken, and may be made again: {why}"),
        }
    }
}

impl std::error::Error for Failure {}
