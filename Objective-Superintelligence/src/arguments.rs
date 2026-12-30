//! What the agent takes as its arguments: the agents it asks, and how
//! much each one's answer counts.

use diverge_sdk::civilization::endpoints::civilizations::CivilizationId;
use diverge_sdk::civilization::reference;
use diverge_sdk::shared::relay::Relay;
use rust_decimal::Decimal;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};

/// The agents every decision is put to, each with the weight its
/// answer counts by.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Arguments {
    /// The agents asked. At least one.
    #[schemars(length(min = 1))]
    pub agents: Vec<Agent>,
}

/// One agent asked. `type` says how it is asked: `structured_decision`
/// or `voter`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Agent {
    /// An agent that answers structured decisions itself. The decision
    /// is sent to it as it came.
    StructuredDecision {
        /// The agent's template id.
        template: String,
        /// The agent's index.
        index: u64,
        /// Only for an agent on another civilization: the route to that
        /// civilization, written as a request's `relay` is. `template` and
        /// `index` are then the agent's on that civilization. Leave it out
        /// for an agent on this civilization.
        #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "route")]
        #[schemars(with = "Vec<CivilizationId>", length(min = 1))]
        relay: Option<Vec<CivilizationId>>,
        /// How much this agent's answer counts beside the others': a
        /// number greater than zero. Only the proportions matter:
        /// weights of 1 and 3 average as weights of 0.25 and 0.75 do.
        #[schemars(extend("exclusiveMinimum" = 0))]
        weight: f64,
    },
    /// An agent that votes with the Objective-Superintelligence-Vote
    /// tool, which it must have. It is told that a decision is waiting,
    /// reads it with the tool's `get` and answers it with `vote`. It
    /// needs no support for structured decisions.
    Voter {
        /// The agent's template id.
        template: String,
        /// The agent's index.
        index: u64,
        /// Only for an agent on another civilization: the route to that
        /// civilization, written as a request's `relay` is. `template` and
        /// `index` are then the agent's on that civilization. Leave it out
        /// for an agent on this civilization.
        #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "route")]
        #[schemars(with = "Vec<CivilizationId>", length(min = 1))]
        relay: Option<Vec<CivilizationId>>,
        /// How much this agent's answer counts beside the others': a
        /// number greater than zero. Only the proportions matter:
        /// weights of 1 and 3 average as weights of 0.25 and 0.75 do.
        #[schemars(extend("exclusiveMinimum" = 0))]
        weight: f64,
    },
}

/// A `relay` as the arguments carry one: the route's civilization IDs, one
/// at least. The rules:
///
/// 1. **One spelling of every meaning.** An agent on this civilization has
///    no `relay`. An empty `relay` would say the same, and so would
///    a `null`; both are refused, since the arguments are hashed into
///    the template's id as they are written, and two spellings of
///    one list of agents would be two templates.
/// 2. **Each ID is a civilization ID**, in its one spelling: see
///    [`CivilizationId`].
fn route<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Vec<CivilizationId>>, D::Error> {
    let route = Vec::<CivilizationId>::deserialize(deserializer)?;
    if route.is_empty() {
        return Err(serde::de::Error::custom("`relay` names no civilization: leave it out for an agent on this civilization"));
    }
    Ok(Some(route))
}

impl Agent {
    /// The agent's kind, as its `type` names it.
    pub fn kind(&self) -> &'static str {
        match self {
            Agent::StructuredDecision { .. } => "structured_decision",
            Agent::Voter { .. } => "voter",
        }
    }

    /// The agent's template, by id.
    pub fn template(&self) -> &str {
        match self {
            Agent::StructuredDecision { template, .. } | Agent::Voter { template, .. } => template,
        }
    }

    /// The agent's index among the agents made from its template.
    pub fn index(&self) -> u64 {
        match self {
            Agent::StructuredDecision { index, .. } | Agent::Voter { index, .. } => *index,
        }
    }

    /// The route to the civilization the agent is on; none for an agent on
    /// this civilization.
    pub fn route(&self) -> Option<&[CivilizationId]> {
        match self {
            Agent::StructuredDecision { relay, .. } | Agent::Voter { relay, .. } => relay.as_deref(),
        }
    }

    /// The agent's weight, whichever kind it is.
    pub fn weight(&self) -> f64 {
        match self {
            Agent::StructuredDecision { weight, .. } | Agent::Voter { weight, .. } => *weight,
        }
    }

    /// The agent, as a request to the civilization it is on names it.
    pub fn reference(&self) -> reference::Agent {
        reference::Agent::TemplateIndex {
            template: self.template().to_owned(),
            index: self.index(),
        }
    }

    /// The route every request about the agent takes, as a request's
    /// `relay` is: the agent's own, or none for an agent on this
    /// civilization.
    pub fn relay(&self) -> Option<Relay> {
        self.route().map(|route| Relay(route.to_vec()))
    }

    /// The agent as the run's notification states it: its kind, its
    /// template and index, its `relay` where it has one, whether its
    /// answer counted, and the `error` where it did not. Its weight is
    /// left out: it is the arguments', and the caller has them.
    pub fn tallied(&self, error: Option<&str>) -> Value {
        let mut entry = json!({ "type": self.kind(), "template": self.template(), "index": self.index() });
        if let Some(relay) = self.route() {
            entry["relay"] = json!(relay);
        }
        entry["succeeded"] = json!(error.is_none());
        if let Some(error) = error {
            entry["error"] = json!(error);
        }
        entry
    }
}

impl Arguments {
    /// Each agent's weight as the decimal the averaging is done in,
    /// in the arguments' order; or why the arguments cannot be taken.
    ///
    /// The rules, beyond the shape serde holds them to:
    ///
    /// 1. There is at least one agent.
    /// 2. Every weight is greater than zero, and a number a decimal
    ///    can hold: not infinite, not NaN, not beyond its range.
    pub fn weights(&self) -> Result<Vec<Decimal>, String> {
        if self.agents.is_empty() {
            return Err("`agents` lists no agent, and there must be at least one".to_owned());
        }
        self.agents
            .iter()
            .enumerate()
            .map(|(position, agent)| match Decimal::try_from(agent.weight()) {
                Ok(weight) if weight > Decimal::ZERO => Ok(weight),
                _ => Err(format!("the weight of agent {position} is {}, and a weight is a number greater than zero", agent.weight())),
            })
            .collect()
    }
}
