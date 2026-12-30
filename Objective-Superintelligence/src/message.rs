//! A message to one agent, watched.

use diverge_sdk::civilization::agent_log::Item;
use diverge_sdk::civilization::endpoints::agents::message;
use diverge_sdk::civilization::endpoints::agents::message::client::request::{Frame, Message};
use diverge_sdk::civilization::endpoints::agents::message::server::response;
use diverge_sdk::civilization::endpoints::logs::Entry;
use diverge_sdk::shared::containers::info::{Lacking, Modality};
use futures_util::StreamExt as _;

use crate::arguments::Agent;
use crate::civilization::Civilization;
use crate::fault::{Fault, said};

/// What the agent is refused, where its messages are.
const DOING: &str = "message this agent";

/// Send `message` to `agent`, watching, and read what comes back until
/// `take` makes something of an item. An agent with a `relay` is reached
/// on the civilization its route ends at: the request carries the route,
/// and what is read here is that civilization's stream, by the same
/// rules.
///
/// 1. **A request that is not taken up has one answer**, which says why
///    in place of the first item.
/// 2. **Otherwise every item is of the agent's log for this message**,
///    and each is handed to `take`.
/// 3. **The stream ends with the agent's run**, by itself: nothing is
///    timed. Where `take` made nothing of any item by then, the agent
///    stopped without doing what it was asked: `without` says what.
/// 4. **Letting go of this early ends the watch**: the stream, dropped
///    before its end, sends its request's cancel.
pub async fn watch<T>(civilization: &Civilization, agent: &Agent, message: Message, justification: &str, without: &str, mut take: impl FnMut(Item) -> Option<T>) -> Result<T, Fault> {
    let request = &Frame {
        justification: Some(justification.to_owned()),
        agent: agent.reference(),
        message,
        watch: Some(true),
        relay: agent.relay(),
    };
    let (stream, _cancel) = civilization.open(|handle| async move { message::client::execute::watch(&handle, request).await }).await?;
    let mut stream = std::pin::pin!(stream);
    let mut taken_up = false;
    while let Some(frame) = stream.next().await {
        match frame {
            Ok(response::Frame::Item(entry)) => {
                taken_up = true;
                if let Entry::Agent(entry) = entry
                    && let Some(taken) = take(entry.item)
                {
                    return Ok(taken);
                }
            }
            // Rule 1.
            Ok(answer) => return Err(refusal(answer, without)),
            Err(error) => return Err(Fault::broken(error)),
        }
    }
    // Rule 3.
    Err(Fault::Settled(if taken_up { format!("it stopped without {without}") } else { "the civilization ended the request with no answer".to_owned() }))
}

/// Rule 1 of [`watch`]: why the message was not taken up.
fn refusal(answer: response::Frame, without: &str) -> Fault {
    Fault::Settled(match answer {
        response::Frame::Unauthorized => return Fault::refused(DOING, None),
        response::Frame::UnauthorizedWithMessage(message) => return Fault::refused(DOING, Some(message)),
        response::Frame::UnauthorizedWithError(error) => return Fault::undecided(DOING, &error),
        response::Frame::Error(error) => said(&error),
        response::Frame::NoChat => "it takes no chat messages".to_owned(),
        response::Frame::NoStructuredDecisions => "it takes no structured decisions".to_owned(),
        response::Frame::UnsupportedModalities(lacking) => lacks(&lacking),
        response::Frame::Dropped | response::Frame::Delivered | response::Frame::Item(_) => format!("it stopped without {without}"),
    })
}

/// What of a decision an agent does not take, by where it is.
fn lacks(lacking: &Lacking) -> String {
    let kinds = |kinds: &[Modality]| {
        let kinds: Vec<&str> = kinds
            .iter()
            .map(|kind| match kind {
                Modality::Image => "images",
                Modality::Audio => "audio",
                Modality::File => "files",
            })
            .collect();
        kinds.join(" or ")
    };
    let places: Vec<String> = [("the prompt", &lacking.prompt), ("the instructions", &lacking.instruction), ("the choices", &lacking.choice)]
        .into_iter()
        .filter(|(_, lacking)| !lacking.is_empty())
        .map(|(place, lacking)| format!("{} in {place}", kinds(lacking)))
        .collect();
    format!("it does not take {}", places.join(", nor "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use diverge_sdk::shared::error::Error;
    use serde_json::json;

    #[test]
    fn each_refusal_says_why() {
        let lacking = Lacking { prompt: vec![Modality::Image, Modality::File], instruction: Vec::new(), choice: vec![Modality::Audio] };
        for (answer, why) in [
            (response::Frame::Unauthorized, "not authorized to message this agent"),
            (response::Frame::UnauthorizedWithMessage("ask Ronald first".into()), "not authorized to message this agent: ask Ronald first"),
            (response::Frame::Error(Error(json!("no such agent"))), "no such agent"),
            (response::Frame::NoChat, "it takes no chat messages"),
            (response::Frame::NoStructuredDecisions, "it takes no structured decisions"),
            (response::Frame::UnsupportedModalities(lacking), "it does not take images or files in the prompt, nor audio in the choices"),
            (response::Frame::Dropped, "it stopped without voting"),
        ] {
            assert_eq!(refusal(answer, "voting"), Fault::Settled(why.into()));
        }
        assert!(matches!(refusal(response::Frame::UnauthorizedWithError(Error(json!("it did not start"))), "voting"), Fault::Undecided(_)));
    }
}
