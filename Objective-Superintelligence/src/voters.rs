//! One decision, put to one voter, and what came of it.

use diverge_sdk::civilization::client::StreamError;
use diverge_sdk::civilization::endpoints::agents::message;
use diverge_sdk::civilization::endpoints::agents::message::client::request::{Frame, Message, Recipient};
use diverge_sdk::civilization::reference;
use diverge_sdk::shared::containers::structured_decisions::Question;
use diverge_sdk::wire::client::handle::Handle;
use futures_util::StreamExt as _;
use rmcp::model::ContentBlock;

use crate::arguments::Agent;
use crate::civilization::Civilization;
use crate::outcome::Outcome;
use crate::votes;

/// What a voter is sent when a decision is put in its queue, word for
/// word.
pub const MESSAGE: &str = "<Objective-Superintelligence>\nYou have a new structured decision in the queue.\n</Objective-Superintelligence>";

/// Put the decision in `voter`'s queue in the Vote tool, tell the
/// voter so, watching, and wait for its vote for as long as the watch
/// lasts.
///
/// The voter is reached where it is: the tool's API request and the
/// message carry its `relay`, so a voter on another civilization is queued
/// in the Vote tool of that civilization and told there; see [`votes`]. The
/// rules:
///
/// 1. **The vote is queued first**, with the API's one request: the
///    voter and the decision as it came. Its head is waited for, and
///    comes only once the vote is in the voter's queue and its answer
///    is waited for. A vote the tool does not take is a failure, and
///    the voter is told nothing.
/// 2. **Only then is the voter sent [`MESSAGE`]**, a chat, watched,
///    with its `relay`. The watch is what gives the voter its time:
///    the stream lasts while the voter works on the message, and ends
///    when its run does.
/// 3. **A vote ends the wait.** The moment the request's answer
///    carries the vote and ends, the watch is cancelled and let go,
///    and the outcome is the vote: the voter's answers. An answer that
///    ends empty or breaks off first is a failure, and the watch is
///    cancelled and let go the same.
/// 4. **The watch's end, with no vote, lets go of the request**, and
///    the outcome is a failure; a watch that could not be opened has
///    ended. The message could not be sent, the civilization refused it, the
///    stream broke, or the voter went idle without voting. Letting go
///    is the cancellation, and nothing more is sent: the tool takes the
///    vote out of the voter's queue. Where the vote and the watch's end
///    are both in, the vote is taken; a vote still on its way when the
///    watch ends is lost with the request.
/// 5. **A connection found dead is forgotten**, so the next decision
///    dials: the API's request by rule 7 of [`votes`], and the watch
///    where it could not be opened or its stream broke off because the
///    connection went away. The outcome is a failure all the same.
///
/// Nothing is timed: the wait ends by itself when the vote comes or
/// the voter's run ends, and nothing is tried again.
pub async fn poll(civilization: &Civilization, handle: &Handle, tool: &reference::Tool, voter: &Agent, content: &[ContentBlock], questions: &[Question]) -> Outcome {
    // Rule 1.
    let Some(answer) = votes::post(civilization, handle, tool, voter, content, questions).await else {
        return Outcome::Failure;
    };
    let mut vote = std::pin::pin!(votes::answers(civilization, answer));
    // Rule 2.
    let request = Frame {
        agent: Recipient::Here(voter.reference()),
        message: Message::Chat {
            content: vec![ContentBlock::text(MESSAGE)],
        },
        watch: Some(true),
        relay: voter.relay(),
        account: None,
    };
    match message::client::execute::watch(handle, &request).await {
        Ok((stream, cancel)) => {
            let mut stream = std::pin::pin!(stream);
            loop {
                tokio::select! {
                    // Rule 4: where both are in, the vote is taken.
                    biased;
                    // Rule 3.
                    answers = &mut vote => {
                        let _ = cancel.cancel().await;
                        return answers.map(Outcome::Answer).unwrap_or(Outcome::Failure);
                    }
                    frame = stream.next() => {
                        match frame {
                            Some(Ok(_)) => {}
                            Some(Err(StreamError::Closed)) => {
                                // Rule 5.
                                civilization.forget().await;
                                break;
                            }
                            _ => break,
                        }
                    }
                }
            }
        }
        // Rule 5.
        Err(_) => civilization.forget().await,
    }
    // Rule 4: returning lets go of the request's answer, unfinished.
    Outcome::Failure
}
