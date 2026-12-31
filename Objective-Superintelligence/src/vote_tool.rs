//! The Vote tool of a voter, and how it is found.

use chrono::{DateTime, Utc};
use diverge_sdk::civilization::endpoints::tools::list;
use diverge_sdk::civilization::endpoints::tools::list::server::response::Frame;
use diverge_sdk::civilization::reference;
use futures_util::StreamExt as _;

use crate::arguments::Agent;
use crate::civilization::Civilization;
use crate::fault::{Fault, said};

/// The Vote tool this agent works with: the digest of the release of
/// `objective-superintelligence-vote` it was built against, every
/// platform of it. The digest is the image. The tool's image holds
/// nothing of this one, so the two are released as a pair, the Vote
/// tool first, and this is set to what that release published before
/// the agent is released. Version 1.0.5.
const VOTE_DIGEST: &str = "sha256:449f4030dc199fbb65eb3f3ced6ed740240dbe430954edc945830f3a34326d63";

/// Why a voter's tools are listed, as the request says it.
const FINDING: &str = "To find this voter's Vote tool, for a structured decision.";

/// What the agent is refused, where the list is.
const DOING: &str = "list this agent's tools, to find its Vote tool";

/// The Vote tool of `voter`, on the civilization it is on. The rules:
///
/// 1. **It is a tool the voter has now, of the image
///    [`VOTE_DIGEST`]**, whatever else its template says: its
///    authorizer, or more memory. The voter's tools are listed to find
///    it, for every decision, so one given to it later is found.
/// 2. **Of several, the one made last.**
/// 3. **With none, the voter cannot be asked.**
pub async fn find(civilization: &Civilization, voter: &Agent) -> Result<reference::Tool, Fault> {
    let request = &list::client::request::Frame {
        justification: Some(FINDING.to_owned()),
        relay: voter.relay(),
        filter: list::client::request::Filter {
            owners: vec![reference::Owner::Agent(voter.reference())],
            attached: Some(true),
            ..Default::default()
        },
        arguments: false,
        count: None,
    };
    let (mut tools, _cancel) = civilization.open(|handle| async move { list::client::execute::execute(&handle, request).await }).await?;
    let mut found = Vec::new();
    loop {
        match tools.next().await {
            Some(Ok(Frame::Added(tool))) => found.push((tool.template.image.digest, tool.created, tool.id)),
            // The list is whole. Dropping it ends the watch.
            Some(Ok(Frame::Listed)) => break,
            Some(Ok(Frame::Changed(_) | Frame::Removed(_))) => {}
            Some(Ok(Frame::Unauthorized)) => return Err(Fault::refused(DOING, None)),
            Some(Ok(Frame::UnauthorizedWithMessage(message))) => return Err(Fault::refused(DOING, Some(message))),
            Some(Ok(Frame::UnauthorizedWithError(error))) => return Err(Fault::undecided(DOING, &error)),
            Some(Ok(Frame::Error(error))) => return Err(Fault::Settled(format!("its tools could not be listed: {}", said(&error)))),
            Some(Err(error)) => return Err(Fault::broken(error)),
            None => return Err(Fault::Settled("the list of its tools ended before it was whole".to_owned())),
        }
    }
    // Rule 3.
    let template = latest(found).ok_or_else(|| Fault::Settled(format!("it does not have the Vote tool this agent works with, whose image is {VOTE_DIGEST}")))?;
    Ok(reference::Tool {
        template,
        owner: reference::Owner::Agent(voter.reference()),
    })
}

/// Rules 1 and 2 of [`find`]: of tools, each its image's digest, when it
/// was made and its template's id, the template of the Vote tool made
/// last.
fn latest(tools: Vec<(String, DateTime<Utc>, String)>) -> Option<String> {
    tools.into_iter().filter(|(digest, ..)| digest == VOTE_DIGEST).max_by_key(|(_, created, _)| *created).map(|(.., template)| template)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_vote_tool_made_last_is_used() {
        let tool = |digest: &str, created: i64, template: &str| (digest.to_owned(), DateTime::from_timestamp(created, 0).expect("a time"), template.to_owned());
        let other = "sha256:0000000000000000000000000000000000000000000000000000000000000000";
        assert_eq!(latest(vec![tool(VOTE_DIGEST, 5, "a"), tool(VOTE_DIGEST, 9, "b"), tool(VOTE_DIGEST, 7, "c"), tool(other, 12, "d")]).as_deref(), Some("b"));
        assert_eq!(latest(vec![tool(other, 12, "d")]), None);
        assert_eq!(latest(Vec::new()), None);
    }

    /// The agent's own page gives the voters' tool template with the
    /// digest the program looks for.
    #[test]
    fn the_page_names_the_same_digest() {
        assert!(include_str!("../.diverge/DIVERGE.md").contains(VOTE_DIGEST));
    }
}
