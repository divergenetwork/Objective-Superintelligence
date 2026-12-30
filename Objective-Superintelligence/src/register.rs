//! `POST /register`: the arguments, once.

use axum::Json;
use axum::http::StatusCode;
use diverge_sdk::container_proxy::inside::register::request::Request;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use tokio::sync::OnceCell;

use crate::arguments::{Agent, Arguments};

/// What a run needs of the one registration, once it has happened.
pub struct Registered {
    /// The agents asked, in the arguments' order.
    pub agents: Vec<Agent>,
    /// Each agent's weight, in the same order.
    pub weights: Vec<Decimal>,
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
/// 3. Otherwise `204`.
pub async fn register(Json(request): Json<Request>) -> Result<StatusCode, (StatusCode, Json<Value>)> {
    // Rule 1.
    let refused = |error: String| (StatusCode::BAD_REQUEST, Json(json!({ "kind": "arguments", "error": error })));
    let arguments = serde_json::from_value::<Arguments>(request.arguments).map_err(|error| refused(error.to_string()))?;
    let weights = arguments.weights().map_err(refused)?;
    // Rule 2.
    REGISTERED
        .set(Registered { agents: arguments.agents, weights })
        .map_err(|_| (StatusCode::CONFLICT, Json(json!({ "kind": "registered", "error": "the agent is registered, and it never changes" }))))?;
    // Rule 3.
    Ok(StatusCode::NO_CONTENT)
}
