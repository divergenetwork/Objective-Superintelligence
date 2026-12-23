//! `POST /register`: the arguments, once.

use axum::Json;
use axum::http::StatusCode;
use diverge_sdk::container_proxy::inside::register;
use diverge_sdk::container_proxy::inside::register::response::Response;
use diverge_sdk::civilization::reference;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use tokio::sync::OnceCell;

use crate::arguments::{Agent, Arguments};
use crate::dependency;
use crate::permissions::permissions;

/// What a run needs of the one registration, once it has happened.
pub struct Registered {
    /// The agents asked, in the arguments' order.
    pub agents: Vec<Agent>,
    /// Each agent's weight, in the same order.
    pub weights: Vec<Decimal>,
    /// The Vote tool, as the civilization's API requests name it: on this
    /// civilization and on every other alike.
    pub vote: reference::Tool,
}

/// The one registration, once it has happened.
static REGISTERED: OnceCell<Registered> = OnceCell::const_new();

/// What the agent was registered with; none before it was.
pub fn registered() -> Option<&'static Registered> {
    REGISTERED.get()
}

/// `POST /register`. The rules:
///
/// 1. Arguments that are not [`Arguments`], that list no agent, or
///    that carry a weight that is not greater than zero are `400`.
/// 2. A second registration, whatever it carries, is `409`.
/// 3. Otherwise `200`, declaring, all from the arguments:
///    1. **the Vote tool**, as [`vote`](dependency::vote) makes it,
///       only where some voter has no `relay`: a voter on this civilization
///       votes through this civilization's tool, and the declaration is what
///       lets the agent reach it. A voter on another civilization votes
///       through the tool of that civilization, which it has there;
///    2. **the permissions** of [`permissions`].
///
/// The image the registration says the agent runs plays no part: the
/// Vote tool takes no argument, and serves every agent that has it.
pub async fn register(Json(request): Json<register::request::Request>) -> Result<(StatusCode, Json<Response>), (StatusCode, Json<Value>)> {
    // Rule 1.
    let refused = |error: String| (StatusCode::BAD_REQUEST, Json(json!({ "kind": "arguments", "error": error })));
    let arguments = serde_json::from_value::<Arguments>(request.arguments).map_err(|error| refused(error.to_string()))?;
    let weights = arguments.weights().map_err(refused)?;
    let vote = dependency::vote().map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "kind": "image", "error": error }))))?;
    // Rule 3.1.
    let declared = arguments.agents.iter().any(|agent| matches!(agent, Agent::Voter { .. }) && agent.route().is_none());
    // Rule 3.2.
    let response = Response {
        dependencies: if declared { vec![vote.template] } else { Vec::new() },
        permissions: permissions(&arguments.agents, declared),
    };
    // Rule 2.
    match REGISTERED.set(Registered {
        agents: arguments.agents,
        weights,
        vote: vote.reference,
    }) {
        Ok(()) => Ok((StatusCode::OK, Json(response))),
        Err(_) => Err((StatusCode::CONFLICT, Json(json!({ "kind": "registered", "error": "the agent is registered, and it never changes" })))),
    }
}
