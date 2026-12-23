//! The Vote tool's API, as the agent asks it.
//!
//! One request, `POST` [`PREFIX`], the API's root path itself, on the
//! civilization's `tools api`, which carries it to the Vote tool's
//! program and its answer back. The rules:
//!
//! 1. **[`post`] is `POST` [`PREFIX`]**, that path exactly, with the
//!    voter and the decision:
//!    `{"voter":{"template":…,"index":…},"content":[…],"questions":[…]}`,
//!    its type `application/json` and its length stated. The body goes
//!    out in pieces of at most [`CHUNK_SIZE`], each once the civilization has
//!    taken the one before it, and then its end.
//! 2. **The head is the vote in.** The tool sends its head only once
//!    the vote is in the voter's queue and its answer is waited for,
//!    and [`post`] waits for it: `200` is the vote queued; any other
//!    status is none.
//! 3. **The body is the vote.** It stays empty until the voter votes,
//!    is then `{"answers":{…}}`, and ends; [`answers`] reads it to its
//!    end, however long. A body that ends empty is a vote that can no
//!    longer come.
//! 4. **Letting go of the answer is the cancellation.** The answer,
//!    dropped before its finish, sends its request's cancel; the
//!    civilization drops the request to the tool, and the tool takes the
//!    vote out of the voter's queue. That is the one way a vote is
//!    cancelled: no request is sent for it.
//! 5. **The tool is reached where the voter is.** The request names
//!    the tool by its template's id, which is one on every civilization, and
//!    carries the voter's `relay`: none for a voter on this civilization,
//!    and for one on another the route to it, so that the civilization the
//!    route ends at serves it, from the tool the voter has there.
//! 6. **What did not reach the tool is said as nothing.** A request
//!    that could not be opened, whose body could not be written, that
//!    the civilization refused (no such tool, forbidden, no API, its error),
//!    or whose answer broke off is no answer, and the voter's outcome
//!    is then a failure; why is not said. The civilization refuses a request
//!    by answering it and finishing it, before it reads the body: the
//!    rest of the body is then not sent, and the answer is read for
//!    what it is.
//! 7. **A connection found dead is forgotten, so the next decision
//!    dials.** It is found dead where the request could not be opened
//!    on it, where a piece of its body or its end could not be written
//!    because the connection failed, and where its answer broke off
//!    because the connection went away, before its head or in its body.
//!    A body cut short because the civilization had already finished the
//!    request finds nothing wrong with the connection: the answer says
//!    what came of the request. The request that found it dead is still
//!    no answer, by rule 6; only the next decision dials again.
//! 8. **Nothing is timed and nothing is tried again.** The answer's
//!    body is relayed as it arrives, so the wait lasts as long as the
//!    vote takes.

use diverge_sdk::CHUNK_SIZE;
use diverge_sdk::civilization::client::StreamError;
use diverge_sdk::civilization::endpoints::tools::api;
use diverge_sdk::civilization::endpoints::tools::api::client::execute::{Api, ExecuteStream};
use diverge_sdk::civilization::endpoints::tools::api::server::response::Frame;
use diverge_sdk::civilization::reference;
use diverge_sdk::shared::containers::api::request::{Head, PREFIX};
use diverge_sdk::shared::containers::structured_decisions::{Answer, Question};
use diverge_sdk::wire::client::handle::{Handle, SendError};
use futures_util::StreamExt as _;
use indexmap::IndexMap;
use rmcp::model::ContentBlock;
use serde::Deserialize;
use serde_json::json;

use crate::arguments::Agent;
use crate::civilization::Civilization;

/// A voter's answers to one decision, each by its question's id.
pub type Answers = IndexMap<String, Answer>;

/// What the answer's body is, when it is a vote.
#[derive(Deserialize)]
struct Voted {
    /// The voter's answers.
    answers: Answers,
}

/// Rules 1 and 2: the decision queued for `voter` in the Vote tool
/// `tool`, reached by rule 5, and the answer, its head in, its body
/// still to be read; none where it got no `200`, by rule 6, and the
/// connection forgotten where it was found dead, by rule 7.
pub async fn post(civilization: &Civilization, handle: &Handle, tool: &reference::Tool, voter: &Agent, content: &[ContentBlock], questions: &[Question]) -> Option<ExecuteStream> {
    let body = json!({
        "voter": { "template": voter.template(), "index": voter.index() },
        "content": content,
        "questions": questions,
    })
    .to_string();
    let request = api::client::request::Frame {
        tool: tool.clone(),
        head: Head {
            method: "POST".to_owned(),
            path: PREFIX.to_owned(),
            headers: vec![("content-type".to_owned(), "application/json".to_owned()), ("content-length".to_owned(), body.len().to_string())],
        },
        relay: voter.relay(),
    };
    let (mut answer, way) = match api::client::execute::execute(handle, &request).await {
        Ok(opened) => opened,
        Err(_) => {
            // Rule 7.
            civilization.forget().await;
            return None;
        }
    };
    match send(&way, body.as_bytes()).await {
        // Rule 6: a request the civilization has finished is read for its
        // answer.
        Ok(()) | Err(SendError::Scope) => {}
        Err(SendError::Connection(_) | SendError::Router) => {
            // Rule 7.
            civilization.forget().await;
            return None;
        }
    }
    match answer.next().await {
        // Rule 2.
        Some(Ok(Frame::Head(head))) if head.status == 200 => Some(answer),
        Some(Err(StreamError::Closed)) => {
            // Rule 7.
            civilization.forget().await;
            None
        }
        // Rules 2 and 6.
        _ => None,
    }
}

/// Rule 1: the body, in pieces of at most [`CHUNK_SIZE`], each sent
/// once the civilization has taken the one before it, and then its end. The
/// first piece, or the end, that could not be written stops it, and
/// why is the answer: the connection's failure, or the request's scope
/// already finished, by rules 6 and 7.
async fn send(way: &Api, body: &[u8]) -> Result<(), SendError> {
    for piece in body.chunks(CHUNK_SIZE) {
        way.body(piece).await?;
    }
    way.end().await
}

/// Rule 3: the vote the answer's body carries, read to its end; none
/// where the body ended empty, broke off, by an error of the civilization's
/// or of the stream's, or is not a vote. The answer is taken, so that
/// this, dropped unfinished, lets go of it, by rule 4. A body that
/// broke off because the connection went away forgets it, by rule 7.
pub async fn answers(civilization: &Civilization, mut answer: ExecuteStream) -> Option<Answers> {
    let mut body = Vec::new();
    while let Some(frame) = answer.next().await {
        let bytes = match frame {
            Ok(Frame::Body(bytes)) => bytes,
            Err(StreamError::Closed) => {
                // Rule 7.
                civilization.forget().await;
                return None;
            }
            _ => return None,
        };
        body.extend_from_slice(&bytes);
    }
    // An empty body is no JSON, and so no vote.
    serde_json::from_slice::<Voted>(&body).ok().map(|voted| voted.answers)
}
