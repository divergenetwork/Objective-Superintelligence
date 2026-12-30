//! A voter's Vote tool's API, as the agent asks it.
//!
//! One request, `POST` [`PREFIX`], the API's root path itself, on the
//! civilization's `tools api`, which carries it to the Vote tool's
//! program and its answer back. The rules:
//!
//! 1. **The body is the decision**: `{"content":[…],"questions":[…]}`,
//!    its type `application/json` and its length stated. It goes out in
//!    pieces of at most [`CHUNK_SIZE`], each once the civilization has
//!    taken the one before it, and then its end.
//! 2. **The head is the decision in the queue.** The tool sends its head
//!    only then, and [`post`] waits for it: any status but `200` is a
//!    refusal of the tool's, and its body says why.
//! 3. **The answer's body is the vote.** It stays empty until the voter
//!    votes, is then `{"answers":{…}}`, and ends; [`answers`] reads it
//!    to its end, however long that takes.
//! 4. **Letting go of the answer is the cancellation.** Dropped before
//!    its finish, it sends its request's cancel, and the tool takes the
//!    decision out of the queue. That is the one way a vote is
//!    cancelled.
//! 5. **A refusal may come before the body is out.** The civilization
//!    answers and finishes the request then, and the rest of the body
//!    cannot be sent. That says nothing of why: the answer does, so it
//!    is read whatever became of the body.

use diverge_sdk::CHUNK_SIZE;
use diverge_sdk::civilization::endpoints::tools::api;
use diverge_sdk::civilization::endpoints::tools::api::client::execute::{Api, ExecuteStream};
use diverge_sdk::civilization::endpoints::tools::api::server::response::Frame;
use diverge_sdk::civilization::reference;
use diverge_sdk::shared::containers::api::request::{Head, PREFIX};
use diverge_sdk::shared::containers::structured_decisions::{Answer, Question};
use diverge_sdk::wire::client::handle::SendError;
use futures_util::StreamExt as _;
use indexmap::IndexMap;
use rmcp::model::ContentBlock;
use serde::{Deserialize, Serialize};

use crate::arguments::Agent;
use crate::civilization::Civilization;
use crate::fault::{Fault, said};

/// Why the tool's API is asked, as the request says it.
const QUEUEING: &str = "To put a structured decision in this voter's queue.";

/// What the agent is refused, where the API is.
const DOING: &str = "use this agent's Vote tool";

/// The request's body: rule 1.
#[derive(Serialize)]
struct Asked<'a> {
    content: &'a [ContentBlock],
    questions: &'a [Question],
}

/// What the answer's body is, when it is a vote.
#[derive(Deserialize)]
struct Voted {
    /// The voter's answers, each by its question's id.
    answers: IndexMap<String, Answer>,
}

/// The decision as [`post`] sends it: rule 1.
pub fn body(content: &[ContentBlock], questions: &[Question]) -> Result<Vec<u8>, String> {
    serde_json::to_vec(&Asked { content, questions }).map_err(|error| format!("the decision could not be written: {error}"))
}

/// Rules 1, 2 and 5: the decision `body` put in the queue of `tool`,
/// the Vote tool of `voter`; the answer, its head in, its body still to
/// be read.
pub async fn post(civilization: &Civilization, tool: &reference::Tool, voter: &Agent, body: &[u8]) -> Result<ExecuteStream, Fault> {
    let request = &api::client::request::Frame {
        justification: Some(QUEUEING.to_owned()),
        tool: tool.clone(),
        head: Head {
            method: "POST".to_owned(),
            path: PREFIX.to_owned(),
            headers: vec![("content-type".to_owned(), "application/json".to_owned()), ("content-length".to_owned(), body.len().to_string())],
        },
        relay: voter.relay(),
    };
    let (mut answer, way) = civilization.open(|handle| async move { api::client::execute::execute(&handle, request).await }).await?;
    // Rule 5.
    let _ = send(&way, body).await;
    Err(match answer.next().await {
        Some(Ok(Frame::Head(head))) if head.status == 200 => return Ok(answer),
        Some(Ok(Frame::Head(head))) => Fault::Settled(format!("its Vote tool did not take the decision ({}): {}", head.status, text(answer).await)),
        Some(Ok(Frame::Unauthorized)) => Fault::refused(DOING, None),
        Some(Ok(Frame::UnauthorizedWithMessage(message))) => Fault::refused(DOING, Some(message)),
        Some(Ok(Frame::UnauthorizedWithError(error))) => Fault::undecided(DOING, &error),
        Some(Ok(Frame::NotFound)) => Fault::Settled("it no longer has its Vote tool".to_owned()),
        Some(Ok(Frame::NoApi)) => Fault::Settled("its Vote tool has no API".to_owned()),
        Some(Ok(Frame::Error(error))) => Fault::Settled(format!("its Vote tool could not be used: {}", said(&error))),
        Some(Ok(Frame::Body(_))) | None => Fault::Settled("its Vote tool gave no answer".to_owned()),
        Some(Err(error)) => Fault::broken(error),
    })
}

/// Rule 1: the body, and then its end.
async fn send(way: &Api, body: &[u8]) -> Result<(), SendError> {
    for piece in body.chunks(CHUNK_SIZE) {
        way.body(piece).await?;
    }
    way.end().await
}

/// An answer's body as text, as much of it as comes.
async fn text(mut answer: ExecuteStream) -> String {
    let mut body = Vec::new();
    while let Some(Ok(Frame::Body(bytes))) = answer.next().await {
        body.extend_from_slice(&bytes);
    }
    String::from_utf8_lossy(&body).into_owned()
}

/// Rule 3: the vote the answer's body carries, read to its end; or why
/// there is none. The answer is taken, so that this, dropped unfinished,
/// lets go of it, by rule 4.
pub async fn answers(mut answer: ExecuteStream) -> Result<IndexMap<String, Answer>, String> {
    let mut body = Vec::new();
    while let Some(frame) = answer.next().await {
        match frame {
            Ok(Frame::Body(bytes)) => body.extend_from_slice(&bytes),
            Ok(Frame::Error(error)) => return Err(format!("its Vote tool stopped before the vote came: {}", said(&error))),
            _ => return Err("the connection to its Vote tool was lost before the vote came".to_owned()),
        }
    }
    if body.is_empty() {
        return Err("its Vote tool stopped before the vote came".to_owned());
    }
    serde_json::from_slice::<Voted>(&body).map(|voted| voted.answers).map_err(|error| format!("its Vote tool's answer is not a vote: {error}"))
}
