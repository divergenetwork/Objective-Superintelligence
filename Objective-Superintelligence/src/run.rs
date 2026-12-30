//! `POST /run` and `POST /enqueue`: decisions, no chat, and no run of
//! its own.
//!
//! The rules:
//!
//! 1. A chat run is `400`: the agent's image declares no chat, so the
//!    civilization never sends one, and the program takes none. A chat
//!    enqueue is `400` the same.
//! 2. A run of the agent's own is `400`, `autonomous`: the program
//!    never asks for one, so the proxy never sends one.
//! 3. A decision before the registration is `409`, `unregistered`.
//! 4. Otherwise the run is `200`, server-sent events, each chunk one
//!    event's data. Every decision the run takes — the one it began
//!    with, and each a `POST /enqueue` hands it while it is open — is
//!    worked on at once, beside the others, and has:
//!    1. the decision, echoed as it was handed over, under its key,
//!       when the run takes it — before anything is asked of anyone,
//!       so the civilization logs it and whoever watches it sees it taken
//!       up;
//!    2. once every agent's outcome is in, as [`outcomes`] gathers
//!       them, one notification, not fatal: every agent asked, as
//!       [`tally`] states it;
//!    3. at once after it, the answers, one
//!       `structured_decisions_response` under the decision's key:
//!       every question's weighted average, as [`average`] states it.
//!
//!    Decisions finish in whatever order their agents answer.
//! 5. A decision that cannot be answered — no agent with an answer
//!    that fits, or answers too large to average — has no answers in
//!    place of step 4.3. No answer is made up. Once the run ends, one
//!    fatal notification names each such decision by its key, and
//!    says why: where no answer counts, why each agent's does not.
//! 6. **The run ends at its last look**: once no decision is being
//!    worked on, under the lock every `POST /enqueue` takes, it takes
//!    a decision still queued, or closes. A `POST /enqueue` after the
//!    close, or to no run, is `409`, `closed`, and the proxy starts
//!    the next run with it. One that finds the run open is `204` at
//!    once.
//! 7. Nothing is timed: the run lasts as long as the agents asked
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
use futures_util::future::join_all;
use futures_util::stream::FuturesUnordered;
use futures_util::{Stream, StreamExt as _};
use tokio::sync::Mutex;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use serde_json::{Value, json};

use crate::arguments::Agent;
use crate::ask::ask;
use crate::average::{Outcome, average, uncounted};
use crate::civilization::Civilization;
use crate::failure::Failure;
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

/// Where `POST /enqueue` hands the open run its decisions: `None`
/// while no run is open. Rule 6.
static OPEN: Mutex<Option<UnboundedSender<Decision>>> = Mutex::const_new(None);

/// Rules 1 to 7.
pub async fn run(State(civilization): State<Arc<Civilization>>, Json(request): Json<run::request::Request>) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, Refusal> {
    let decision = match request {
        run::request::Request::StructuredDecisions(decision) => decision,
        run::request::Request::Chat { .. } => return Err(no_chat()),
        run::request::Request::Autonomous => return Err(no_autonomous()),
    };
    let Some(registered) = register::registered() else {
        return Err((StatusCode::CONFLICT, Json(json!({ "kind": "unregistered", "error": "the agent is not registered" }))));
    };
    let (queue, mut queued): (UnboundedSender<Decision>, UnboundedReceiver<Decision>) = unbounded_channel();
    *OPEN.lock().await = Some(queue);
    let events = async_stream::stream! {
        let mut working = FuturesUnordered::new();
        let mut unanswered: Vec<String> = Vec::new();
        let mut next = Some(decision);
        loop {
            // Rule 4.1: a decision taken is echoed, and set to work.
            if let Some(decision) = next.take() {
                if let Some(event) = event(&echo(&decision)) {
                    yield Ok(event);
                }
                working.push(decide(civilization.clone(), registered, decision));
            }
            if working.is_empty() {
                // Rule 6: the last look.
                let mut open = OPEN.lock().await;
                match queued.try_recv() {
                    Ok(decision) => next = Some(decision),
                    Err(_) => {
                        *open = None;
                        break;
                    }
                }
                continue;
            }
            let finished = tokio::select! {
                Some(decision) = queued.recv() => {
                    next = Some(decision);
                    None
                }
                Some(finished) = working.next() => Some(finished),
            };
            // Rules 4.2 and 4.3, one after the other.
            if let Some((key, tallied, last)) = finished {
                if let Some(event) = event(&tallied) {
                    yield Ok(event);
                }
                match last {
                    Ok(answers) => {
                        if let Some(event) = event(&answers) {
                            yield Ok(event);
                        }
                    }
                    Err(failure) => unanswered.push(format!("{key}: {failure}")),
                }
            }
        }
        // Rule 5.
        if !unanswered.is_empty() {
            let failed = AgenticLoopChunk::Notification(NotificationChunk {
                r#type: Default::default(),
                is_fatal: true,
                message: Value::String(unanswered.join("\n")),
                meta: None,
            });
            if let Some(event) = event(&failed) {
                yield Ok(event);
            }
        }
    };
    Ok(Sse::new(events).keep_alive(KeepAlive::default()))
}

/// The decision as the run took it: rule 4.1.
fn echo(decision: &Decision) -> AgenticLoopChunk {
    AgenticLoopChunk::UserStructuredDecisions(UserStructuredDecisionsChunk {
        r#type: Default::default(),
        decision: decision.clone(),
        meta: None,
    })
}

/// One decision worked to its end: its key, the tally of rule 4.2, and
/// the answers of rule 4.3 or why there are none (rule 5).
async fn decide(civilization: Arc<Civilization>, registered: &'static register::Registered, decision: Decision) -> (String, AgenticLoopChunk, Result<AgenticLoopChunk, String>) {
    let outcomes = outcomes(&civilization, registered, &decision).await;
    let tallied = AgenticLoopChunk::Notification(NotificationChunk {
        r#type: Default::default(),
        is_fatal: false,
        message: tally(&registered.agents, &decision.questions, &outcomes),
        meta: None,
    });
    let last = average(&decision.questions, &outcomes, &registered.weights)
        .map(|decisions| {
            AgenticLoopChunk::StructuredDecisionsResponse(StructuredDecisionsResponseChunk {
                r#type: Default::default(),
                key: Some(decision.key.clone()),
                decisions,
                meta: None,
            })
        })
        .map_err(|failure| match failure {
            Failure::NoAnswers => format!("{failure}{}", reasons(&registered.agents, &decision.questions, &outcomes)),
            Failure::Overflow => failure.to_string(),
        });
    (decision.key, tallied, last)
}

/// Rules 1 and 6: a decision joins the open run, and a chat is refused.
pub async fn enqueue(Json(request): Json<enqueue::request::Request>) -> Result<StatusCode, Refusal> {
    let decision = match request {
        enqueue::request::Request::StructuredDecisions(decision) => decision,
        enqueue::request::Request::Chat { .. } => return Err(no_chat()),
    };
    match OPEN.lock().await.as_ref() {
        Some(open) if open.send(decision).is_ok() => Ok(StatusCode::NO_CONTENT),
        _ => Err((StatusCode::CONFLICT, Json(json!({ "kind": "closed" })))),
    }
}

/// The decision put to every agent at once, and what each made of it,
/// in the arguments' order. The agents do not wait on one another, and
/// one's failure is its own outcome and not the decision's. The rules:
///
/// 1. **A structured decision agent is asked by a message**: see
///    [`ask`].
/// 2. **A voter is asked through the queue** of its Vote tool, and
///    told of it by a message: see [`poll`].
async fn outcomes(civilization: &Civilization, registered: &register::Registered, decision: &Decision) -> Vec<Outcome> {
    join_all(registered.agents.iter().map(|agent| one(civilization, agent, decision))).await
}

/// One agent's outcome, by its kind.
async fn one(civilization: &Civilization, agent: &Agent, decision: &Decision) -> Outcome {
    match agent {
        // Rule 1.
        Agent::StructuredDecision { .. } => ask(civilization, agent, &decision.content, &decision.questions).await,
        // Rule 2.
        Agent::Voter { .. } => poll(civilization, agent, &decision.content, &decision.questions).await,
    }
}

/// Rule 5 of the module: why each agent's answer does not count, one to
/// a line.
fn reasons(agents: &[Agent], questions: &[Question], outcomes: &[Outcome]) -> String {
    agents
        .iter()
        .zip(outcomes)
        .filter_map(|(agent, outcome)| uncounted(questions, outcome).map(|why| format!("\n- {} {} of the template {}: {why}", agent.kind(), agent.index(), agent.template())))
        .collect()
}

/// The message of rule 4.2's notification: a JSON array, one entry
/// per agent, in the arguments' order, each as
/// [`Agent::tallied`] writes it. The rules:
///
/// 1. **Flat.** The array is the whole message: no `kind`, and nothing
///    around it.
/// 2. **`succeeded` is whether the agent's answer counted** in the
///    average, as [`uncounted`] states it: it answered, and its answer
///    fits every question. One that did not has an `error`, why.
fn tally(agents: &[Agent], questions: &[Question], outcomes: &[Outcome]) -> Value {
    Value::Array(agents.iter().zip(outcomes).map(|(agent, outcome)| agent.tallied(uncounted(questions, outcome))).collect())
}

/// A chunk as one event's data; none for a chunk that cannot be
/// written, which is then not sent at all.
fn event(chunk: &AgenticLoopChunk) -> Option<Event> {
    serde_json::to_string(chunk).ok().map(|data| Event::default().data(data))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decision() -> enqueue::request::Request {
        serde_json::from_value(json!({ "type": "structured_decisions", "key": "k", "content": [], "questions": [] })).expect("a decision")
    }

    /// The tally and the reasons say of each agent whether its answer
    /// counted, and why not.
    #[test]
    fn an_answer_that_does_not_count_says_why() {
        let agents: Vec<Agent> = serde_json::from_value(json!([
            { "type": "voter", "template": "9f2c", "index": 2, "weight": 1.0 },
            { "type": "structured_decision", "template": "77aa", "index": 0, "relay": ["abc"], "weight": 1.0 },
            { "type": "voter", "template": "9f2c", "index": 3, "weight": 1.0 },
        ]))
        .expect("agents");
        let questions: Vec<Question> = serde_json::from_value(json!([{ "type": "noul", "id": "q", "instructions": [] }])).expect("questions");
        let answer = serde_json::from_value(json!({ "q": { "noul": 1 } })).expect("an answer");
        let outcomes = [Err("ask Ronald first".to_owned()), Ok(answer), Ok(Default::default())];
        assert_eq!(
            tally(&agents, &questions, &outcomes).to_string(),
            r#"[{"type":"voter","template":"9f2c","index":2,"succeeded":false,"error":"ask Ronald first"},{"type":"structured_decision","template":"77aa","index":0,"relay":["abc"],"succeeded":true},{"type":"voter","template":"9f2c","index":3,"succeeded":false,"error":"its answers do not fit the questions"}]"#
        );
        assert_eq!(reasons(&agents, &questions, &outcomes), "\n- voter 2 of the template 9f2c: ask Ronald first\n- voter 3 of the template 9f2c: its answers do not fit the questions");
    }

    /// Rules 1 and 6: a chat is refused; a decision with no run open is
    /// `closed`; one that finds a run open joins it.
    #[tokio::test]
    async fn enqueue_joins_only_an_open_run() {
        let chat = serde_json::from_value(json!({ "type": "chat", "messages": [] })).expect("a chat");
        assert_eq!(enqueue(Json(chat)).await.expect_err("a chat").0, StatusCode::BAD_REQUEST);
        assert_eq!(enqueue(Json(decision())).await.expect_err("no run").0, StatusCode::CONFLICT);
        let (queue, mut queued) = unbounded_channel();
        *OPEN.lock().await = Some(queue);
        assert_eq!(enqueue(Json(decision())).await.expect("joined"), StatusCode::NO_CONTENT);
        assert_eq!(queued.try_recv().expect("queued").key, "k");
        drop(queued);
        assert_eq!(enqueue(Json(decision())).await.expect_err("ended").0, StatusCode::CONFLICT);
        *OPEN.lock().await = None;
    }
}
