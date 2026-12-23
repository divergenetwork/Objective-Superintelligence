//! One decision, put to one structured decision agent, and what came
//! of it.

use diverge_sdk::civilization::agent_log;
use diverge_sdk::civilization::agent_log::Item;
use diverge_sdk::civilization::client::StreamError;
use diverge_sdk::civilization::endpoints::agents::message;
use diverge_sdk::civilization::endpoints::agents::message::client::request::{Frame, Message, Recipient};
use diverge_sdk::civilization::endpoints::agents::message::server::response;
use diverge_sdk::civilization::endpoints::logs::server::response::Entry;
use diverge_sdk::shared::containers::structured_decisions;
use diverge_sdk::shared::containers::structured_decisions::Question;
use diverge_sdk::wire::client::handle::Handle;
use futures_util::StreamExt as _;
use rmcp::model::ContentBlock;

use crate::arguments::Agent;
use crate::civilization::Civilization;
use crate::outcome::Outcome;
use crate::shuffle::shuffled;

/// Put the decision to `agent`, watching, and read what comes back to
/// its end. The agent is sent the decision with each choice's options
/// in an order of its own, and each score's levels as they are: see
/// [`shuffled`]. An agent with a `relay` is asked on the civilization its route
/// ends at: the request carries the route, and this civilization and each
/// after it carry the request on and the answers back, so what is
/// read here is that civilization's stream, by the same rules.
///
/// A watched message answers with the agent's log for that message,
/// and the rules here follow the rules of that stream:
///
/// 1. **The first item is the echo**: the decision as the agent took
///    it up, carrying the id its answer will carry.
/// 2. **The answer is the response with the echo's id.** It is the
///    last item the civilization sends, and it is the [`Outcome::Answer`]:
///    each answer as the agent said it, by [`said`].
/// 3. **Anything else that ends the stream is a failure**: a refusal
///    in place of the echo (forbidden, a route that could not be
///    taken, no structured decisions,
///    modalities the agent does not take, an error, `dropped`), a
///    stream that could not be opened or broke, or a stream that ends
///    — as it does at the agent's going idle — with no response of
///    that id. Items between the echo and the answer are the agent's
///    work and are passed over.
/// 4. **A connection found dead is forgotten**, so the next decision
///    dials: where the stream could not be opened, and where it broke
///    off because the connection went away. The outcome is a failure
///    all the same, by rule 3.
///
/// Nothing is timed: the stream ends by itself when the agent's run
/// does, and nothing is tried again.
pub async fn ask(civilization: &Civilization, handle: &Handle, agent: &Agent, content: &[ContentBlock], questions: &[Question]) -> Outcome {
    let request = Frame {
        agent: Recipient::Here(agent.reference()),
        message: Message::StructuredDecisions {
            content: content.to_vec(),
            // Each choice's options in an order drawn for this agent.
            questions: shuffled(questions),
        },
        watch: Some(true),
        relay: agent.relay(),
        account: None,
    };
    // The cancel is held to the end and never used: letting go of it
    // early must not be what ends the watch.
    let (stream, _cancel) = match message::client::execute::watch(handle, &request).await {
        Ok(opened) => opened,
        Err(_) => {
            // Rule 4.
            civilization.forget().await;
            return Outcome::Failure;
        }
    };
    let mut stream = std::pin::pin!(stream);
    let mut echoed = None;
    while let Some(frame) = stream.next().await {
        let entry = match frame {
            Ok(response::Frame::Item(Entry::Agent(entry))) => entry,
            Err(StreamError::Closed) => {
                // Rule 4.
                civilization.forget().await;
                return Outcome::Failure;
            }
            // Rule 3.
            _ => return Outcome::Failure,
        };
        match entry.item {
            Item::UserStructuredDecisions(echo) if echoed.is_none() => echoed = Some(echo.id),
            Item::StructuredDecisionsResponse(answer) if echoed == Some(answer.id) => {
                return Outcome::Answer(answer.decisions.into_iter().map(|(question, kept)| (question, said(kept))).collect());
            }
            _ => {}
        }
    }
    Outcome::Failure
}

/// An answer as the agent's program said it, out of the answer its
/// civilization's log kept: the probabilities, and neither the `choice` nor
/// the `score` the civilization computed from them. What is averaged is what
/// an agent says, probabilities alone, and the civilization that logs the
/// average computes its `choice` and `score` as it does any agent's.
fn said(kept: agent_log::Answer) -> structured_decisions::Answer {
    match kept {
        agent_log::Answer::Noul(noul) => structured_decisions::Answer::Noul(noul),
        agent_log::Answer::Choice(choice) => structured_decisions::Answer::Choice(structured_decisions::Choice {
            probabilities: choice.probabilities,
        }),
        agent_log::Answer::Score(score) => structured_decisions::Answer::Score(structured_decisions::Score {
            probabilities: score.probabilities,
        }),
    }
}
