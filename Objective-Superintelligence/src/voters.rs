//! One decision, put to one voter, and what came of it.

use std::convert::Infallible;

use diverge_sdk::civilization::endpoints::agents::message::client::request::Message;
use diverge_sdk::shared::containers::structured_decisions::Question;
use rmcp::model::ContentBlock;

use crate::arguments::Agent;
use crate::average::Outcome;
use crate::civilization::Civilization;
use crate::fault::once_more;
use crate::message::watch;
use crate::{vote_tool, votes};

/// What a voter is sent when a decision is put in its queue, word for
/// word.
pub const MESSAGE: &str = "<Objective-Superintelligence>\nYou have a new structured decision in the queue.\n</Objective-Superintelligence>";

/// Why the voter is sent it, as the request says it.
const TELLING: &str = "To tell this voter that a structured decision is waiting for its vote.";

/// Put the decision in the queue of `voter`'s Vote tool, tell the voter
/// so, and wait for its vote for as long as its run lasts.
///
/// The voter is reached where it is: every request carries its `relay`.
/// The rules:
///
/// 1. **Its Vote tool is found first**: see [`vote_tool::find`].
/// 2. **The decision is queued next**, by [`votes::post`], which waits
///    until it is in. Where either fails, the voter is told nothing.
/// 3. **Only then is the voter sent [`MESSAGE`]**, a chat, watched. The
///    watch is what gives the voter its time: it lasts while the voter
///    works on the message, and ends when its run does.
/// 4. **The vote ends the wait**, and so does an answer that breaks off
///    without one. The watch is then let go of.
/// 5. **The watch's end, with no vote, ends it too**, with why. The
///    queue's request is let go of, which takes the decision out of the
///    queue. Where the vote and the watch's end are both in, the vote is
///    taken.
///
/// Nothing is timed.
pub async fn poll(civilization: &Civilization, voter: &Agent, content: &[ContentBlock], questions: &[Question]) -> Outcome {
    // Rule 1.
    let tool = once_more(|| vote_tool::find(civilization, voter)).await?;
    // Rule 2.
    let body = votes::body(content, questions)?;
    let answer = once_more(|| votes::post(civilization, &tool, voter, &body)).await?;
    // Rule 3.
    let told = once_more(|| {
        let message = Message::Chat {
            content: vec![ContentBlock::text(MESSAGE)],
        };
        watch::<Infallible>(civilization, voter, message, TELLING, "voting", |_| None)
    });
    tokio::select! {
        // Rule 5: where both are in, the vote is taken.
        biased;
        // Rule 4.
        vote = votes::answers(answer) => vote,
        Err(why) = told => Err(why),
    }
}
