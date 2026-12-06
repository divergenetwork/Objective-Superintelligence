//! `POST /run` and `POST /enqueue`: one decision, no chat, and no run
//! of its own.
//!
//! The rules:
//!
//! 1. A chat run is `400`: the agent's image declares no chat, so the
//!    daemon never sends one, and the program takes none. An enqueue
//!    is chat by definition, and is `400` the same.
//! 2. A run of the agent's own is `400`, `autonomous`: the program
//!    never asks for one, so the proxy never sends one.
//! 3. A decision before the registration is `409`, `unregistered`.
//! 4. Otherwise the run is `200`, server-sent events, each chunk one
//!    event's data:
//!    1. the decision, echoed as it was handed over, under its key —
//!       first, before anything is asked of anyone, so the daemon
//!       logs it and whoever watches it sees it taken up;
//!    2. once every agent's outcome is in, as [`outcomes`] gathers
//!       them, one notification, not fatal: every agent asked, as
//!       [`tally`] states it;
//!    3. the answers, one `structured_decisions_response`: every
//!       question's weighted average, as [`average`] states it;
//!    4. the end of the stream.
//! 5. A decision that cannot be answered — no agent with an answer
//!    that fits, or answers too large to average — has, in place of
//!    step 4.3, one fatal notification saying why. No answer is made
//!    up.
//! 6. Nothing is timed: the run lasts as long as the agents asked
//!    take. A comment goes out on the stream when it is quiet, so the
//!    connection is never idle for long; the proxy reads only data.

use std::convert::Infallible;
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use diverge_sdk::container_proxy::inside::agent::{enqueue, run};
use diverge_sdk::provider::endpoints::containers::agents::run::server::response::{AgenticLoopChunk, NotificationChunk, StructuredDecisionsResponseChunk, UserStructuredDecisionsChunk};
use diverge_sdk::shared::containers::structured_decisions::{Decision, Question};
use diverge_sdk::wire::client::handle::Handle;
use futures_util::Stream;
use futures_util::future::join_all;
use serde_json::{Value, json};

use crate::arguments::Agent;
use crate::ask::ask;
use crate::average::{average, counts};
use crate::daemon::Daemon;
use crate::outcome::Outcome;
use crate::register;
use crate::voters::poll;

/// A refusal: the status, and a JSON reason.
type Refusal = (StatusCode, Json<Value>);

/// What a chat is refused with: rule 1.
fn no_chat() -> Refusal {
    (StatusCode::BAD_REQUEST, Json(json!({ "kind": "content", "error": "this agent takes structured decisions only, and no chat" })))
}

/// What a run of the agent's own is refused with: rule 2.
fn no_autonomous() -> Refusal {
    (StatusCode::BAD_REQUEST, Json(json!({ "kind": "autonomous", "error": "this agent never asks for a run of its own" })))
}

/// Rules 1 to 6.
pub async fn run(State(daemon): State<Arc<Daemon>>, Json(request): Json<run::request::Request>) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, Refusal> {
    let decision = match request {
        run::request::Request::StructuredDecisions(decision) => decision,
        run::request::Request::Chat { .. } => return Err(no_chat()),
        run::request::Request::Autonomous => return Err(no_autonomous()),
    };
    let Some(registered) = register::registered() else {
        return Err((StatusCode::CONFLICT, Json(json!({ "kind": "unregistered", "error": "the agent is not registered" }))));
    };
    let events = async_stream::stream! {
        // Rule 4.1.
        let echo = AgenticLoopChunk::UserStructuredDecisions(UserStructuredDecisionsChunk {
            r#type: Default::default(),
            decision: decision.clone(),
            meta: None,
        });
        if let Some(event) = event(&echo) {
            yield Ok(event);
        }
        // Rule 4.2.
        let outcomes = outcomes(&daemon, registered, &decision).await;
        let tallied = AgenticLoopChunk::Notification(NotificationChunk {
            r#type: Default::default(),
            is_fatal: false,
            message: tally(&registered.agents, &decision.questions, &outcomes),
            meta: None,
        });
        if let Some(event) = event(&tallied) {
            yield Ok(event);
        }
        // Rules 4.3 and 5.
        let last = match average(&decision.questions, &outcomes, &registered.weights) {
            Ok(decisions) => AgenticLoopChunk::StructuredDecisionsResponse(StructuredDecisionsResponseChunk {
                r#type: Default::default(),
                decisions,
                meta: None,
            }),
            Err(failure) => AgenticLoopChunk::Notification(NotificationChunk {
                r#type: Default::default(),
                is_fatal: true,
                message: Value::String(failure.to_string()),
                meta: None,
            }),
        };
        if let Some(event) = event(&last) {
            yield Ok(event);
        }
    };
    Ok(Sse::new(events).keep_alive(KeepAlive::default()))
}

/// Rule 1.
pub async fn enqueue(Json(_request): Json<enqueue::request::Request>) -> Refusal {
    no_chat()
}

/// The decision put to every agent at once, and what each made of it,
/// in the arguments' order. The agents do not wait on one another, and
/// one's failure is its own outcome and not the decision's. The rules:
///
/// 1. **One connection to the daemon** carries every agent's requests:
///    the one held, or one dialled now. Where none can be dialled,
///    every agent's outcome is a failure.
/// 2. **A structured decision agent is asked by a message**: see
///    [`ask`].
/// 3. **A voter is asked through its queue** in the Vote tool, and
///    told of it by a message: see [`poll`].
async fn outcomes(daemon: &Daemon, registered: &register::Registered, decision: &Decision) -> Vec<Outcome> {
    // Rule 1.
    let Ok(handle) = daemon.handle().await else {
        return vec![Outcome::Failure; registered.agents.len()];
    };
    join_all(registered.agents.iter().map(|agent| one(daemon, &handle, registered, agent, decision))).await
}

/// One agent's outcome, by its kind: rules 2 and 3 of [`outcomes`].
async fn one(daemon: &Daemon, handle: &Handle, registered: &register::Registered, agent: &Agent, decision: &Decision) -> Outcome {
    match agent {
        Agent::StructuredDecision { .. } => ask(daemon, handle, agent, &decision.content, &decision.questions).await,
        Agent::Voter { .. } => poll(daemon, handle, &registered.vote, agent, &decision.content, &decision.questions).await,
    }
}

/// The message of rule 4.2's notification: a JSON array, one entry
/// per agent, in the arguments' order, each as
/// [`Agent::tallied`] writes it. The rules:
///
/// 1. **Flat.** The array is the whole message: no `kind`, and nothing
///    around it.
/// 2. **`succeeded` is whether the agent's answer counted** in the
///    average, as [`counts`] states it: it answered, and its answer
///    fits every question. A failure, and an answer that does not
///    fit, are both `false`, and which is not said.
fn tally(agents: &[Agent], questions: &[Question], outcomes: &[Outcome]) -> Value {
    Value::Array(agents.iter().zip(outcomes).map(|(agent, outcome)| agent.tallied(counts(questions, outcome))).collect())
}

/// A chunk as one event's data; none for a chunk that cannot be
/// written, which is then not sent at all.
fn event(chunk: &AgenticLoopChunk) -> Option<Event> {
    serde_json::to_string(chunk).ok().map(|data| Event::default().data(data))
}
