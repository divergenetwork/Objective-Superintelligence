//! One decision, put to one structured decision agent, and what came
//! of it.

use diverge_sdk::civilization::agent_log;
use diverge_sdk::civilization::agent_log::Item;
use diverge_sdk::civilization::endpoints::agents::message::client::request::Message;
use diverge_sdk::shared::containers::structured_decisions;
use diverge_sdk::shared::containers::structured_decisions::Question;
use rmcp::model::ContentBlock;

use crate::arguments::Agent;
use crate::average::Outcome;
use crate::civilization::Civilization;
use crate::fault::once_more;
use crate::message::watch;
use crate::shuffle::shuffled;

/// Why the agent is sent the decision, as the request says it.
const ASKING: &str = "To have this agent answer a structured decision.";

/// Put the decision to `agent`, and read its answer. The agent is sent
/// the decision with each choice's options in an order of its own, and
/// each score's levels as they are: see [`shuffled`].
///
/// 1. **The first item is the echo**: the decision as the agent took
///    it up, carrying the id its answer will carry.
/// 2. **The answer is the response with the echo's id**: each answer as
///    the agent said it, by [`said`]. The items between are the
///    agent's work, and are passed over.
/// 3. **Anything else is why there is none**: see [`watch`].
pub async fn ask(civilization: &Civilization, agent: &Agent, content: &[ContentBlock], questions: &[Question]) -> Outcome {
    once_more(|| {
        let message = Message::StructuredDecisions {
            content: content.to_vec(),
            questions: shuffled(questions),
        };
        let mut echoed = None;
        watch(civilization, agent, message, ASKING, "answering", move |item| match item {
            Item::UserStructuredDecisions(echo) if echoed.is_none() => {
                echoed = Some(echo.id);
                None
            }
            Item::StructuredDecisionsResponse(answer) if echoed == Some(answer.id) => Some(answer.decisions.into_iter().map(|(question, kept)| (question, said(kept))).collect()),
            _ => None,
        })
    })
    .await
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
