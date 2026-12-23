//! The tool's API: a vote put in a voter's queue, and waited for.
//!
//! One request, `POST` [`PATH`], the API's root path itself, which the
//! civilization carries to this program from whoever holds `api` over the
//! tool: the Objective-Superintelligence agent, for each voter it puts
//! a decision to. See [`post`]. A vote is one entry in one voter's
//! queue, named by its id: a random 32-bit number, which stays the
//! tool's own. `get` hands it to the voter as eight lowercase hex
//! digits, and `vote` takes it back; the request never sees it.
//!
//! Every refusal is a JSON object with a `kind` and an `error`. The
//! rules every vote keeps:
//!
//! 1. **The waiter exists before the row.** The tool draws the id,
//!    registers the request's waiter on it, and only then puts the
//!    vote in the queue. Where the id is in use, it leaves that waiter
//!    and draws again. So `get` never hands out a vote nobody waits
//!    on.
//! 2. **The head means "in".** The `200` head is sent only once the
//!    vote's row is committed. The agent tells the voter of the
//!    decision only once it has the head.
//! 3. **Letting go of the request is the cancellation.** Where the
//!    request, or its answer's body, is dropped before the vote, the
//!    vote is taken out and the waiter leaves: see [`Waiting`]. So it
//!    is where the agent lets go at the end of the voter's turn, where
//!    the agent ends, and where a relay between them breaks.
//! 4. **One delete settles every race.** The `vote` tool and a request
//!    let go of each take the vote out by deleting its row, and only
//!    one of them finds it: see [`queue`]. Where the store fails as
//!    the `vote` tool takes the vote out, the waiter leaves all the
//!    same, and the body ends empty.
//! 5. **A vote with no waiter goes nowhere.** The `vote` tool takes the
//!    entry out, finds nobody to hand the vote to, and tells the voter
//!    the decision has closed. By rules 1 and 3, that is only ever
//!    after the request was let go of.
//! 6. **A restart loses every vote.** The table is emptied at the
//!    pool's first use, and every request ended with the container
//!    that answered it.
//! 7. **No caller is refused.** Whoever holds `api` over the tool may
//!    put a vote in any voter's queue; the civilization's grant is the whole
//!    of the gate.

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
use tokio::sync::oneshot;

use crate::failure::Failure;
use crate::random::random;
use crate::server::State;
use crate::store::queue;
use crate::waiters::Answers;

/// The path of [`post`]: the API's root path itself, which the SDK
/// names as the prefix of every path an API request may reach.
pub const PATH: &str = PREFIX;

/// A refusal: its status, and its reason.
type Refusal = (StatusCode, Json<Value>);

/// A refusal, with its kind and why.
fn refused(status: StatusCode, kind: &str, error: &str) -> Refusal {
    (status, Json(json!({ "kind": kind, "error": error })))
}

/// A store that failed, as its refusal.
fn store(failure: Failure) -> Refusal {
    refused(StatusCode::SERVICE_UNAVAILABLE, "store", &failure.to_string())
}

/// [`post`]'s request: the voter, and the decision put to it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    /// The voter whose queue the decision is put in.
    voter: Voter,
    /// What is being decided on: the prompt every question is about.
    content: Vec<ContentBlock>,
    /// The questions, each with its own id.
    questions: Vec<Question>,
}

/// A voter, as [`post`] names it: the template it was made from and
/// its index among the agents made from that template, as the civilization
/// attests it when it calls `get` and `vote`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Voter {
    /// The agent's template, by id.
    template: String,
    /// The agent's index among the agents made from that template.
    index: u64,
}

/// [`post`]'s body, once the vote is in.
#[derive(Debug, Clone, Serialize)]
struct Voted {
    /// The voter's answers, by question id, in the questions' order.
    answers: Answers,
}

/// `POST` [`PATH`]: the decision put in the voter's queue, and the vote
/// waited for. The rules:
///
/// 1. **The body is the request**:
///    `{"voter":{"template":…,"index":…},"content":[…],"questions":[…]}`,
///    every member given and no other, and a voter whose template is
///    not empty. Otherwise `400`, kind `body`. No `Content-Type` is
///    read: the body is JSON whatever it says.
/// 2. **The questions are what a decision's must be**, as [`validate`]
///    holds them to, since the vote is checked against them. Otherwise
///    `400`, kind `questions`.
/// 3. **The vote is put in on a task of its own**, and waited for: see
///    [`queued`]. A request let go of meanwhile does not cut the
///    insert short, so the vote is never taken out before it is in:
///    the task's answer, the request's hold on the vote, is dropped
///    when the task ends, and takes the vote out then. A task that
///    ends before it answers is `500`, kind `ended`.
/// 4. **The head is `200`, `application/json`, sent once the vote is
///    in**, its row committed and its waiter registered.
/// 5. **The body is the vote.** It stays empty until the voter votes,
///    is then `{"answers":{<question id>: Answer}}`, and ends. It ends
///    empty where no vote can come: the store failed as the voter's
///    vote took the entry out, and the waiter left (rule 4 of
///    [`vote::call`](crate::vote::call)). The hold is then dropped as
///    the body ends, and takes the entry out, where it is still there.
/// 6. **The hold goes with the body.** Dropped before the vote, as
///    when the caller lets go of the request, it takes the vote out
///    and leaves: see [`Waiting`]. Nothing times the body out.
pub async fn post(Shared(state): Shared<Arc<State>>, body: Bytes) -> Result<Response, Refusal> {
    // Rule 1.
    let asked: Asked = serde_json::from_slice(&body).map_err(|error| refused(StatusCode::BAD_REQUEST, "body", &error.to_string()))?;
    if asked.voter.template.is_empty() {
        return Err(refused(StatusCode::BAD_REQUEST, "body", "`voter.template` is empty, and names no agent"));
    }
    // Rule 2.
    validate(&asked.questions).map_err(|invalid| refused(StatusCode::BAD_REQUEST, "questions", &invalid.to_string()))?;
    let content = serde_json::to_string(&asked.content).map_err(|error| refused(StatusCode::BAD_REQUEST, "body", &error.to_string()))?;
    let questions = serde_json::to_string(&asked.questions).map_err(|error| refused(StatusCode::BAD_REQUEST, "body", &error.to_string()))?;
    // Rule 3.
    let (waiting, vote) = match tokio::spawn(queued(state, asked.voter, content, questions)).await {
        Ok(queued) => queued?,
        Err(error) => return Err(refused(StatusCode::INTERNAL_SERVER_ERROR, "ended", &error.to_string())),
    };
    // Rules 4 to 6.
    Ok(answered(waiting, vote))
}

/// Rule 3 of [`post`]: the decision, its content and its questions as
/// JSON text, put in `voter`'s queue as a vote under an id drawn for
/// it; the request's hold on the vote, and where the vote will arrive.
/// The rules:
///
/// 1. **The id is drawn at random**, 32 bits, and the waiter is
///    registered on it first. Where a waiter is registered on it
///    already, another id is drawn.
/// 2. **The hold is taken before the insert**, so that from then on
///    any end but a vote takes the vote out and leaves.
/// 3. **The vote is put in.** Where its id is in use in the queue, the
///    hold is let go of without taking anything out, since that row is
///    another's; the waiter leaves, and another id is drawn.
/// 4. **A store that fails is `503`**, kind `store`. The hold is
///    dropped as it is: it takes out the vote, which the insert may
///    have put in all the same, and leaves.
async fn queued(state: Arc<State>, voter: Voter, content: String, questions: String) -> Result<(Waiting, oneshot::Receiver<Answers>), Refusal> {
    let pool = state.store.pool(&state.client).await.map_err(store)?;
    loop {
        // Rule 1: the low 32 bits of a random number.
        let entry = random() as u32;
        let Some(vote) = state.waiters.wait(entry).await else {
            continue;
        };
        // Rule 2.
        let mut waiting = Waiting { state: Arc::clone(&state), entry, armed: true };
        match queue::put(pool, entry, &voter.template, voter.index, &content, &questions).await {
            Ok(true) => return Ok((waiting, vote)),
            // Rule 3.
            Ok(false) => {
                waiting.over();
                state.waiters.leave(entry).await;
            }
            // Rule 4.
            Err(error) => return Err(store(error.into())),
        }
    }
}

/// A request's hold on its vote, from just before the vote is put in
/// until the vote is handed to it. Dropped before it is
/// [`over`](Self::over), it takes the vote out and leaves: rule 3 of
/// the [module](self).
struct Waiting {
    /// The state the vote is kept in.
    state: Arc<State>,
    /// The vote held.
    entry: u32,
    /// Whether the hold is still on, so that dropping it takes the vote
    /// out.
    armed: bool,
}

impl Waiting {
    /// The hold is over: the vote came, or the id was another's. Dropping
    /// it does nothing.
    fn over(&mut self) {
        self.armed = false;
    }
}

impl Drop for Waiting {
    /// The vote taken out, where it is still there, then the waiter
    /// left, so that no row is ever without its waiter; on a task of
    /// its own, since a drop cannot wait for either. With no runtime to
    /// run it on, the program is ending, and every vote with it.
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let state = Arc::clone(&self.state);
        let entry = self.entry;
        runtime.spawn(async move {
            if let Ok(pool) = state.store.pool(&state.client).await {
                let _ = queue::claim(pool, entry).await;
            }
            state.waiters.leave(entry).await;
        });
    }
}

/// Rules 4 to 6 of [`post`]: `200`, `application/json`, its body
/// streamed and holding `waiting` until it is done. The body stays
/// empty until `vote` arrives; it is then `{"answers":{…}}`, the hold
/// over, and the body ends. Where the hand is let go of without a
/// vote, it ends empty, and the hold is dropped as it is.
fn answered(mut waiting: Waiting, vote: oneshot::Receiver<Answers>) -> Response {
    let voted = async move {
        let Ok(answers) = vote.await else {
            return None;
        };
        waiting.over();
        Some(answers)
    };
    let body = stream::once(voted).filter_map(|answers| ready(answers.map(|answers| serde_json::to_vec(&Voted { answers }).map(Bytes::from))));
    ([(CONTENT_TYPE, "application/json")], Body::from_stream(body)).into_response()
}
