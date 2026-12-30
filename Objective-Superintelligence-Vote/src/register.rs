//! `POST /register`: the registration, once.

use std::sync::Arc;

use axum::Json;
use axum::extract::State as Shared;
use axum::http::StatusCode;
use diverge_sdk::civilization::key;
use diverge_sdk::container_proxy::inside::register::request::Request;
use diverge_sdk::shared::containers::request::Which;
use serde_json::{Value, json};

use crate::arguments::Arguments;
use crate::server::State;

/// `POST /register`. The rules:
///
/// 1. **Arguments that are not [`Arguments`] are `400`.** The tool
///    takes none, so any member is refused.
/// 2. **A tool that is not one agent's own is `400`.** The image's
///    scope, `instance`, makes every tool of it one agent's, and the
///    queue is that agent's.
/// 3. **A second registration, whatever it carries, is `409`.**
/// 4. **Otherwise `204`.**
pub async fn register(Shared(state): Shared<Arc<State>>, Json(request): Json<Request>) -> Result<StatusCode, (StatusCode, Json<Value>)> {
    let refused = |status, kind: &str, error: &str| (status, Json(json!({ "kind": kind, "error": error })));
    // Rule 1.
    serde_json::from_value::<Arguments>(request.arguments).map_err(|error| refused(StatusCode::BAD_REQUEST, "arguments", &error.to_string()))?;
    // Rule 2.
    let Which::Owner(key::Owner::Agent(agent)) = request.which else {
        return Err(refused(StatusCode::BAD_REQUEST, "owner", "the tool is one agent's own, and this registration names no agent as its owner"));
    };
    // Rule 3.
    state.voter.set(agent).map_err(|_| refused(StatusCode::CONFLICT, "registered", "the tool is registered, and it never changes"))?;
    // Rule 4.
    Ok(StatusCode::NO_CONTENT)
}
