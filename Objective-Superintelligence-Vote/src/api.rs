//! The tool's API: a decision put in the voter's queue, and its vote
//! waited for.
//!
//! One request, `POST` [`PATH`], the API's root path itself, which the
//! Objective-Superintelligence agent makes through the civilization of
//! the Vote tool of each voter it puts a decision to. See [`post`]. The
//! rules:
//!
//! 1. **The head means "in".** The `200` head is sent once the decision
//!    is in the queue. The agent tells the voter of it only once it has
//!    the head.
//! 2. **Letting go of the request is the cancellation.** Where the
//!    request, or its answer's body, is dropped before the vote, the
//!    decision is out of the queue: rule 1 of [`queue`](crate::queue).
//!    So it is where the agent lets go at the end of the voter's turn,
//!    where the agent ends, and where a relay between them breaks.
//! 3. **No caller is refused here.** Whoever is allowed `tools/api` on
//!    the tool, by its own authorizer, may put a decision in this
//!    voter's queue.

use std::sync::Arc;

use axum::Json;
use axum::body::{Body, Bytes};
use axum::extract::State as Shared;
use axum::http::StatusCode;
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use diverge_sdk::shared::containers::api::request::PREFIX;
use diverge_sdk::shared::containers::structured_decisions::{Question, validate};
use futures_util::StreamExt as _;
use futures_util::future::ready;
use futures_util::stream;
use rmcp::model::ContentBlock;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::queue::{Answers, Decision};
use crate::server::State;

/// The path of [`post`]: the API's root path itself, which the SDK
/// names as the prefix of every path an API request may reach.
pub const PATH: &str = PREFIX;

/// [`post`]'s request: the decision.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    /// What is being decided on: the prompt every question is about.
    content: Vec<ContentBlock>,
    /// The questions, each with its own id.
    questions: Vec<Question>,
}

/// [`post`]'s body, once the vote is in.
#[derive(Debug, Clone, Serialize)]
struct Voted {
    /// The voter's answers, by question id, in the questions' order.
    answers: Answers,
}

/// `POST` [`PATH`]: the decision put in the queue, and the vote waited
/// for. The rules:
///
/// 1. **The body is the request**: `{"content":[…],"questions":[…]}`,
///    both members given and no other. Otherwise `400`, kind `body`. No
///    `Content-Type` is read: the body is JSON whatever it says.
/// 2. **The questions are what a decision's must be**, as [`validate`]
///    holds them to, since the vote is checked against them. Otherwise
///    `400`, kind `questions`.
/// 3. **The head is `200`, `application/json`, sent once the decision
///    is in the queue.**
/// 4. **The body is the vote.** It stays empty until the voter votes,
///    is then `{"answers":{<question id>: Answer}}`, and ends. Nothing
///    times it out.
pub async fn post(Shared(state): Shared<Arc<State>>, body: Bytes) -> Result<Response, (StatusCode, Json<Value>)> {
    let refused = |kind: &str, error: String| (StatusCode::BAD_REQUEST, Json(json!({ "kind": kind, "error": error })));
    // Rule 1.
    let Asked { content, questions } = serde_json::from_slice(&body).map_err(|error| refused("body", error.to_string()))?;
    // Rule 2.
    validate(&questions).map_err(|invalid| refused("questions", invalid.to_string()))?;
    let vote = state.queue.put(Decision { content, questions }).await;
    // Rule 4. The body holds where the vote arrives until it is done.
    let body = stream::once(vote).filter_map(|vote| ready(vote.ok().map(|answers| serde_json::to_vec(&Voted { answers }).map(Bytes::from))));
    // Rule 3.
    Ok(([(CONTENT_TYPE, "application/json")], Body::from_stream(body)).into_response())
}
