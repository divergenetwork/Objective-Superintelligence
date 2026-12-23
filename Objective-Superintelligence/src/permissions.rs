//! What the agent asks of the civilization, declared at its registration.

use diverge_sdk::shared::permission::{Grant, Reach, agents, civilizations, tools};

use crate::arguments::Agent;

/// The agent's permissions: what reaching the agents its arguments
/// list takes, and nothing else. `declared` is whether the
/// registration declares the Vote tool. The rules:
///
/// 1. **Everything is known at registration.** The agents every
///    decision is put to are the arguments', so each grant lists
///    exactly what they name, and the same image declares one list
///    here and another there.
/// 2. **An agent on this civilization is reached by `message`**, over
///    agents, within the agents listed: every agent with no `relay`,
///    of either kind, by its template and index, each once, in the
///    order the arguments first name it. A structured decision agent
///    is sent the decision; a voter is told of it. Watching a message
///    is part of sending it, and asks for nothing more.
/// 3. **An agent on another civilization is reached by `relay`**, over
///    remote civilizations, within the civilizations listed: the first ID of every
///    `relay`, each once, in the order the arguments first name it. A
///    civilization handed a request with a `relay` judges only that the
///    caller may relay to the first record; the civilization the route ends
///    at judges the request, as the account the record names. The one
///    grant covers both kinds of request sent that way: the messages,
///    and a voter's requests on the Vote tool's API there.
/// 4. **The Vote tool on this civilization is reached by `api`**, over
///    tools, within `attached`: the tools the agent has, which is the
///    one its registration declared. It is declared only with the
///    tool.
/// 5. **A grant with nothing in it is left out**: no agent on this
///    civilization, no agent on another, no Vote tool declared.
pub fn permissions(agents: &[Agent], declared: bool) -> Vec<Grant> {
    let mut grants = Vec::new();
    // Rule 2.
    let mut local: Vec<agents::Key> = Vec::new();
    // Rule 3.
    let mut hops = Vec::new();
    for agent in agents {
        match agent.route() {
            None => {
                let key = agents::Key {
                    template: agent.template().to_owned(),
                    index: agent.index(),
                };
                if !local.contains(&key) {
                    local.push(key);
                }
            }
            Some(route) => {
                if let Some(first) = route.first()
                    && !hops.contains(first)
                {
                    hops.push(*first);
                }
            }
        }
    }
    // Rule 5, for each.
    if !local.is_empty() {
        grants.push(Grant::Agents(agents::Permission::Over {
            actions: vec![agents::Over::Message],
            within: agents::Within::Agents(local),
        }));
    }
    if !hops.is_empty() {
        grants.push(Grant::Civilizations(civilizations::Permission::Over {
            actions: vec![civilizations::Over::Relay],
            within: Reach::Listed(civilizations::Listed { ids: hops }),
        }));
    }
    // Rule 4.
    if declared {
        grants.push(Grant::Tools(tools::Permission::Over {
            actions: vec![tools::Over::Api],
            within: tools::Within::Attached,
        }));
    }
    grants
}
