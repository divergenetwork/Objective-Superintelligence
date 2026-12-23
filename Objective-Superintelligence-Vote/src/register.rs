//! `POST /register`: the arguments, once.

use axum::Json;
use axum::http::StatusCode;
use diverge_sdk::container_proxy::inside::register;
use diverge_sdk::container_proxy::inside::register::response::Response;
use serde_json::{Value, json};
use tokio::sync::OnceCell;

use crate::arguments::Arguments;

/// The arguments of the one registration, once it has happened.
static REGISTERED: OnceCell<Arguments> = OnceCell::const_new();

/// `POST /register`. The rules:
///
/// 1. **Arguments that are not [`Arguments`] are `400`.** The tool
///    takes none, so any member is refused.
/// 2. **A second registration, whatever it carries, is `409`.**
/// 3. **Otherwise `200`, asking the civilization for nothing**: no
///    dependency and no permission. The tool keeps queues and is
///    called; it reaches nothing of the civilization's.
pub async fn register(Json(request): Json<register::request::Request>) -> Result<(StatusCode, Json<Response>), (StatusCode, Json<Value>)> {
    // Rule 1.
    let arguments = match serde_json::from_value::<Arguments>(request.arguments) {
        Ok(arguments) => arguments,
        Err(error) => return Err((StatusCode::BAD_REQUEST, Json(json!({ "kind": "arguments", "error": error.to_string() })))),
    };
    match REGISTERED.set(arguments) {
        // Rule 3.
        Ok(()) => Ok((StatusCode::OK, Json(Response::default()))),
        // Rule 2.
        Err(_) => Err((StatusCode::CONFLICT, Json(json!({ "kind": "registered", "error": "the tool is registered, and it never changes" })))),
    }
}
