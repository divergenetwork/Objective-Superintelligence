//! Why an agent's answer does not count, as each request finds it.

use std::future::Future;

use diverge_sdk::civilization::client::StreamError;
use diverge_sdk::shared::error::Error;

/// A request that did not do what it was made for, each with why, as the
/// run's notification says it of the agent the request was for.
#[derive(Debug, Clone, PartialEq)]
pub enum Fault {
    /// The authorizer could not decide, and nothing was done.
    Undecided(String),
    /// Anything else, a clean refusal among it: the request is not made
    /// again.
    Settled(String),
}

impl Fault {
    /// The authorizer refused to let this agent do `doing`, with the
    /// message it gave, if any.
    pub fn refused(doing: &str, message: Option<String>) -> Self {
        Fault::Settled(match message {
            Some(message) => format!("not authorized to {doing}: {message}"),
            None => format!("not authorized to {doing}"),
        })
    }

    /// The authorizer could not decide whether this agent may do
    /// `doing`.
    pub fn undecided(doing: &str, error: &Error) -> Self {
        Fault::Undecided(format!("not authorized to {doing}: the authorizer could not decide: {}", said(error)))
    }

    /// The stream of a request's answers broke off.
    pub fn broken<E: std::fmt::Display>(error: StreamError<E>) -> Self {
        Fault::Settled(match error {
            StreamError::Closed => "the connection to the civilization was lost before it answered".to_owned(),
            error => format!("the civilization's answer could not be read: {error}"),
        })
    }

    /// Why.
    fn why(self) -> String {
        match self {
            Fault::Undecided(why) | Fault::Settled(why) => why,
        }
    }
}

/// An error in the words of whoever gave it.
pub fn said(error: &Error) -> String {
    match error.0.as_str() {
        Some(text) => text.to_owned(),
        None => error.0.to_string(),
    }
}

/// A request made, and made once more where the authorizer could not
/// decide on it, since nothing was done then. Nothing else is made
/// again: a refusal is respected, and a request that was sent and then
/// lost may have been acted on.
pub async fn once_more<T, F: Future<Output = Result<T, Fault>>>(request: impl Fn() -> F) -> Result<T, String> {
    let first = request().await;
    let last = if let Err(Fault::Undecided(_)) = first { request().await } else { first };
    last.map_err(Fault::why)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[tokio::test]
    async fn only_an_undecided_request_is_made_again_and_once() {
        let refused = Fault::refused("message this agent", Some("ask Ronald first".into()));
        let undecided = Fault::undecided("message this agent", &Error(json!("it did not start")));
        for (answers, made, last) in [
            (vec![Ok(1)], 1, Ok(1)),
            (vec![Err(refused.clone())], 1, Err("not authorized to message this agent: ask Ronald first")),
            (vec![Err(undecided.clone()), Ok(1)], 2, Ok(1)),
            (vec![Err(undecided.clone()), Err(refused)], 2, Err("not authorized to message this agent: ask Ronald first")),
            (vec![Err(undecided.clone()), Err(undecided)], 2, Err("not authorized to message this agent: the authorizer could not decide: it did not start")),
            (vec![Err(Fault::broken(StreamError::<String>::Closed))], 1, Err("the connection to the civilization was lost before it answered")),
        ] {
            let count = AtomicUsize::new(0);
            let got = once_more(|| {
                let answer = answers[count.fetch_add(1, Ordering::Relaxed)].clone();
                async move { answer }
            })
            .await;
            assert_eq!((got, count.into_inner()), (last.map_err(str::to_owned), made));
        }
    }
}
