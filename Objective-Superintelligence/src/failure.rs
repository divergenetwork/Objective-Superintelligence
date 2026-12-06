//! Why a decision got no answer.

use std::fmt;

/// Why a decision the agent took up ends with no answer: said in the
/// run's one fatal notification, in place of the response.
#[derive(Debug)]
pub enum Failure {
    /// Not one agent gave an answer that fits the questions, so there
    /// is nothing to average.
    NoAnswers,
    /// The answers could not be averaged: a number among them is
    /// beyond what a decimal can hold.
    Overflow,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::NoAnswers => write!(f, "none of the agents asked gave an answer that fits the questions"),
            Failure::Overflow => write!(f, "the agents' answers hold a number too large to average"),
        }
    }
}

impl std::error::Error for Failure {}
