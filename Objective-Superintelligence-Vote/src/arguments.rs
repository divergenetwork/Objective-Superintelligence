//! What the tool takes as its arguments: nothing.

use serde::{Deserialize, Serialize};

/// The arguments the tool is made with: none. Any member is refused.
///
/// The tool is one for every agent that declares its image the same
/// way, and it takes no argument, so every agent that declares it
/// with `{}` shares one tool, and one set of queues.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Arguments {}
