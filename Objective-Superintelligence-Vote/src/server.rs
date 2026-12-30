//! The MCP server: the tool's state, and the two tools every agent is
//! served.

use std::sync::Arc;

use diverge_sdk::civilization::key;
use rmcp::model::{CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation, ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler};
use schemars::JsonSchema;
use serde_json::Value;
use tokio::sync::OnceCell;

use crate::caller::agent;
use crate::failure::Failure;
use crate::queue::Queue;
use crate::{get, vote};

/// What every MCP session and every API request shares.
#[derive(Default)]
pub struct State {
    /// The agent whose tool this is, once registered.
    pub voter: OnceCell<key::Agent>,
    /// Its queue.
    pub queue: Queue,
}

/// The server one MCP session is served by: every session the proxy
/// opens is a clone of one, so the state is the container's.
#[derive(Clone, Default)]
pub struct Server {
    state: Arc<State>,
}

impl Server {
    /// The state, which the API's route shares with the tools.
    pub fn state(&self) -> Arc<State> {
        Arc::clone(&self.state)
    }
}

/// The instructions a caller's MCP client is handed on connecting.
const INSTRUCTIONS: &str = "This tool keeps your queue of structured decisions. When you are told a structured decision is in \
your queue, call `get` to read it, then `vote` with its `id` and one answer for each of its questions.";

/// A tool, its input schema the JSON Schema of `P`.
fn tool<P: JsonSchema>(name: &'static str, description: &'static str) -> Tool {
    let schema = serde_json::to_value(schemars::schema_for!(P)).ok().and_then(|value| value.as_object().cloned()).unwrap_or_default();
    Tool::new(name, description, Arc::new(schema))
}

/// The tools, served to every caller alike: `get` and `vote`.
fn served() -> Vec<Tool> {
    vec![tool::<get::Parameters>(get::NAME, get::DESCRIPTION), tool::<vote::Parameters>(vote::NAME, vote::DESCRIPTION)]
}

/// The call's parameters, as the tool's `P`.
fn parameters<P: serde::de::DeserializeOwned>(request: CallToolRequestParams) -> Result<P, Failure> {
    serde_json::from_value(Value::Object(request.arguments.unwrap_or_default())).map_err(|error| Failure::Parameters(error.to_string()))
}

/// What a call answers with: a structured result, or the parts of a
/// message.
enum Answer {
    /// A structured result.
    Structured(Value),
    /// A message, part by part.
    Parts(Vec<ContentBlock>),
}

/// A tool's answer as a structured result.
fn structured<T: serde::Serialize>(answer: T) -> Result<Answer, Failure> {
    serde_json::to_value(answer).map(Answer::Structured).map_err(|error| Failure::Parameters(error.to_string()))
}

/// The call, by the tool's name, to its answer. `get` and `vote` are
/// the voter's own: whoever else calls has no queue here.
async fn call(state: &State, caller: Option<key::Agent>, request: CallToolRequestParams) -> Result<Answer, Failure> {
    if !voter(state.voter.get(), caller.as_ref()) {
        return Err(Failure::NoQueue);
    }
    if request.name == get::NAME {
        let get::Parameters {} = parameters(request)?;
        Ok(Answer::Parts(get::call(state).await?))
    } else {
        structured(vote::call(state, parameters(request)?).await?)
    }
}

/// Whether `caller` is the agent whose tool this is, by its template and
/// index: a name is not what makes an agent the one it is.
fn voter(own: Option<&key::Agent>, caller: Option<&key::Agent>) -> bool {
    matches!((own, caller), (Some(own), Some(caller)) if own.template == caller.template && own.index == caller.index)
}

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("objective-superintelligence-vote", env!("CARGO_PKG_VERSION")))
            .with_instructions(INSTRUCTIONS)
    }

    /// `get` and `vote`, whoever calls: a call says who may use
    /// them.
    async fn list_tools(&self, _request: Option<PaginatedRequestParams>, _context: RequestContext<RoleServer>) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(served()))
    }

    /// `get` or `vote`, by name. The rules:
    ///
    /// 1. **Only `get` and `vote` are tools.** Any other name is a
    ///    protocol error.
    /// 2. **The caller is read from the civilization's attestation**: see
    ///    [`agent`].
    /// 3. **The call's own failure is its error result**, for the
    ///    caller to read.
    async fn call_tool(&self, request: CallToolRequestParams, context: RequestContext<RoleServer>) -> Result<CallToolResponse, ErrorData> {
        // Rule 1.
        if !served().iter().any(|tool| tool.name == request.name) {
            return Err(ErrorData::invalid_params(format!("the tool has no tool named {}", request.name), None));
        }
        // Rule 2.
        let caller = agent(&context, request.meta.as_ref());
        // Rule 3.
        Ok(CallToolResponse::from(match call(&self.state, caller, request).await {
            Ok(Answer::Structured(value)) => CallToolResult::structured(value),
            Ok(Answer::Parts(parts)) => CallToolResult::success(parts),
            Err(failure) => CallToolResult::error(vec![ContentBlock::text(failure.to_string())]),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_voter_has_the_queue() {
        let agent = |template: &str, index, name: Option<&str>| key::Agent { template: template.into(), index, name: name.map(Into::into) };
        let own = agent("9f2c", 2, Some("judge"));
        assert!(voter(Some(&own), Some(&agent("9f2c", 2, None))));
        for other in [agent("9f2c", 3, Some("judge")), agent("77aa", 2, Some("judge"))] {
            assert!(!voter(Some(&own), Some(&other)));
        }
        assert!(!voter(Some(&own), None) && !voter(None, Some(&own)));
    }
}
