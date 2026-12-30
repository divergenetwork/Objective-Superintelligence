//! `objective-superintelligence`, as an agent container: a structured
//! decision, answered with the weighted average of other agents'
//! answers.
//!
//! The agent is made with a list of agents, each with a weight, each
//! on this civilization or, by a route, on another. It takes structured
//! decisions and nothing else, and for each one it asks every one of
//! those agents at once, through the civilization:
//!
//! - **A structured decision agent** is sent the decision as a
//!   message, watched, and its answer is read from its log: see
//!   [`ask`].
//! - **A voter** has an Objective-Superintelligence-Vote tool of its
//!   own, which is found among its tools: see [`vote_tool`]. The
//!   decision is put in that tool's queue, by one request on its API,
//!   and the voter is told so by a message, watched; its vote comes
//!   back as that request's answer: see [`voters`] and [`votes`].
//!
//! It then states, in one notification, every agent asked, whether its
//! answer counted, and why not, and answers every question with the
//! average of the answers that did, each weighed by its agent's weight:
//! see [`run`] and [`average`].
//!
//! The program is an HTTP server on the container's loopback, at the
//! port [`diverge_sdk::container_proxy::inside::port()`] names, and
//! the proxy beside it is its only caller: `POST /register` once,
//! `POST /run`, which is one decision,
//! and `POST /enqueue`, which is chat and is refused. `--schema`, the
//! program's one argument, prints the JSON Schema of the arguments it
//! takes, which is the `schema` of the image's `/.diverge/DIVERGE.md`
//! frontmatter.
//!
//! # Nothing of the proxy's is counted on at the start
//!
//! The host injects the proxy at runtime, and it may not be up when
//! the program starts. So the civilization is reached when a decision first
//! needs it, and kept: see [`civilization`].

mod arguments;
mod ask;
mod average;
mod civilization;
mod failure;
mod fault;
mod message;
mod register;
mod run;
mod shuffle;
mod vote_tool;
mod voters;
mod votes;

use std::io::Write as _;
use std::sync::Arc;

use crate::arguments::Arguments;
use crate::civilization::Civilization;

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
            let _ = writeln!(std::io::stderr(), "usage: objective-superintelligence [--schema]");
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
/// run shares one [`Civilization`], so the connection to the civilization is made
/// once, when a run first needs it, and made again only after it is
/// found dead. A decision is taken whatever its size: it may hold images,
/// audio and files, and axum's default would refuse one past 2 MB.
async fn serve() {
    let civilization = Arc::new(Civilization::default());
    let app = axum::Router::new()
        .route("/register", axum::routing::post(register::register))
        .route("/run", axum::routing::post(run::run))
        .route("/enqueue", axum::routing::post(run::enqueue))
        .layer(axum::extract::DefaultBodyLimit::disable())
        .with_state(civilization);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", diverge_sdk::container_proxy::inside::port())).await.expect("the port could not be bound");
    axum::serve(listener, app).await.expect("the server stopped unexpectedly");
}
