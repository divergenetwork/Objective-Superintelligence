//! `objective-superintelligence-vote`, as a tool container: the
//! voters' queues of structured decisions, and their votes.
//!
//! The Objective-Superintelligence agent puts a decision to a voter
//! through the tool's API, in one request, `POST /api`: it puts a vote
//! in the voter's queue, its answer is the vote once the voter makes
//! it, and letting go of it before then cancels the vote. See [`api`].
//! Telling the voter that a decision waits is the agent's work, not
//! the tool's.
//!
//! Every agent that has the tool is served two tools over MCP,
//! on its own queue, which its template and index name as the civilization
//! attests them: `get`, the next decision in its queue, and `vote`,
//! its vote on one. See [`caller`].
//!
//! The tool takes no argument, and asks the civilization for nothing: it
//! keeps the queues, and is called.
//!
//! The program is an HTTP server on the container's loopback, at the
//! port [`diverge_sdk::container_proxy::inside::port()`] names, and
//! the proxy beside it is its only caller: `POST /register` once,
//! the MCP server at `/mcp`, and the API at `/api`.
//! `--schema`, the program's one argument, prints the JSON Schema of
//! the arguments it takes, which is the `schema` of the image's
//! `/.diverge/DIVERGE.md` frontmatter.
//!
//! # Nothing of the proxy's is counted on at the start
//!
//! The host injects the proxy at runtime, and it may not be up when
//! the program starts. So the database is reached when a call first
//! needs it, and kept.

mod api;
mod arguments;
mod caller;
mod failure;
mod get;
mod random;
mod register;
mod server;
mod shuffle;
mod store;
mod vote;
mod waiters;

use std::io::Write as _;
use std::sync::Arc;

use axum::extract::DefaultBodyLimit;
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::{StreamableHttpServerConfig, StreamableHttpService};

use crate::arguments::Arguments;
use crate::server::Server;

/// The program: the server, or — on `--schema` — the schema.
///
/// `--schema` alone prints the JSON Schema of [`Arguments`] on stdout
/// and exits 0; no argument is the server, for the container's life;
/// anything else is a usage line on stderr and exit 2. The image's
/// entrypoint never passes the argument: it exists so `/.diverge/DIVERGE.md`
/// is written from the type the registration reads.
fn main() {
    let mut arguments = std::env::args_os().skip(1);
    match (arguments.next(), arguments.next()) {
        (None, None) => {}
        (Some(argument), None) if argument == "--schema" => return schema(),
        _ => {
            let _ = writeln!(std::io::stderr(), "usage: objective-superintelligence-vote [--schema]");
            std::process::exit(2);
        }
    }
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("the runtime could not be built");
    runtime.block_on(serve());
}

/// `--schema`: the JSON Schema of [`Arguments`], pretty-printed on
/// stdout with a trailing newline; a failure to write it is said on
/// stderr and exit 1, never a partial schema passed off as the answer.
fn schema() {
    let text = match serde_json::to_string_pretty(&schemars::schema_for!(Arguments)) {
        Ok(text) => text,
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "{error}");
            std::process::exit(1);
        }
    };
    if let Err(error) = writeln!(std::io::stdout(), "{text}") {
        let _ = writeln!(std::io::stderr(), "{error}");
        std::process::exit(1);
    }
}

/// The server, for the container's life, bound on the loopback: the
/// proxy is the only thing that dials it, and it is beside it. Every
/// MCP session the proxy opens shares one [`Server`], and the API's
/// route shares its state, so the database pool is made once and a
/// vote made over MCP reaches the request that waits for it. The
/// rules:
///
/// 1. **No MCP session ends for being idle, and none for being slow
///    to begin.** rmcp's defaults end a session after five minutes in
///    which neither side sent anything, and one that is not
///    initialized in time; those are for a server behind a network
///    proxy, whose connections die unsaid. The only caller here is
///    the proxy beside this program, on the loopback, and a session
///    of its ends when it ends it or the container does.
/// 2. **A decision is taken whatever its size.** Its content may hold
///    images, audio and files, so `POST /api` reads its body with no
///    limit, where axum's default would refuse one past 2 MB.
/// 3. **A `POST /api` waits as long as the vote takes.** Nothing times
///    it out: it ends with the vote, with its caller, or where no vote
///    can come.
async fn serve() {
    let server = Server::default();
    let state = server.state();
    // Rule 1.
    let mut sessions = LocalSessionManager::default();
    sessions.session_config.keep_alive = None;
    sessions.session_config.init_timeout = None;
    let mcp = StreamableHttpService::new(move || Ok(server.clone()), Arc::new(sessions), StreamableHttpServerConfig::default());
    let app = axum::Router::new()
        .route("/register", axum::routing::post(register::register))
        // Rule 2. Rule 3: no layer bounds it.
        .route(api::PATH, axum::routing::post(api::post).layer(DefaultBodyLimit::disable()))
        .with_state(state)
        .nest_service("/mcp", mcp);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", diverge_sdk::container_proxy::inside::port())).await.expect("the port could not be bound");
    axum::serve(listener, app).await.expect("the server stopped unexpectedly");
}
