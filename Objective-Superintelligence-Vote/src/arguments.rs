//! What the tool takes as its arguments: nothing.

use serde::{Deserialize, Serialize};

/// The tool takes no arguments: `{}`. Any member is refused.
//
// The tool is one for every agent that has its template, and it takes
// no argument, so every agent given it with `{}` shares one tool, and
// one set of queues.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Arguments {}
