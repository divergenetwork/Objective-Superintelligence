//! The one tool the agent depends on, as it declares it.

use diverge_sdk::shared::containers::dependencies::Template;
use diverge_sdk::shared::containers::request::{Image, Reference};
use serde_json::json;

/// The image of the Objective-Superintelligence tool this agent was
/// built against: its digest, compiled in from `tool-image.json`
/// beside the crate. The digest is the image. A new release of the
/// tool is a new digest there, and a new build of this agent.
///
/// The tool's image holds nothing of this one, so the tool is
/// released first. It is told this agent's image as an argument
/// instead: see [`dependency`].
const TOOL_IMAGE: &str = include_str!("../tool-image.json");

/// Diverge's own registry, as an image reference names it.
const REGISTRY: &str = "registry.diverge.network";

/// Where the tool's releases are published there.
const REPOSITORY: &str = "diverge/objective-superintelligence-tool";

/// The agent's one dependency: the Objective-Superintelligence tool,
/// of the image compiled in, made with one argument,
/// `superintelligence_agent_digest`: the digest of `own`, the image
/// this agent runs, as its registration states it. The tool serves
/// `structured_decisions` to an agent of that image, and so to this
/// one. The digest alone is given, and none of the image's
/// references, so that one agent image under any names declares one
/// tool. The agents the tool asks come with each call, from this
/// agent's own arguments, by
/// [`Arguments::called`](crate::arguments::Arguments::called).
///
/// The tool's image is named with where its release is published,
/// [`REGISTRY`] and [`REPOSITORY`], so that any provider that pulls
/// from Diverge's registry fetches it by its digest, and no host has
/// to hold the image beforehand. The reference locates and does not
/// identify: a registry that does not hold that digest serves
/// nothing, and the dependency's id is hashed without it.
///
/// How the tool is kept running, how far it is shared, and the
/// memory and the disk it needs are the tool image's own to say, in
/// its document: lazy, one tool for every agent that declares this
/// same template, whatever its agent template. This declaration adds
/// nothing to its memory or its disk, and names no provider, no mount
/// and nothing exposed. A voter that declares the tool declares it
/// member for member as this does, since the template's id is the
/// hash of all of it.
pub fn dependency(own: &Image) -> Result<Template, String> {
    let mut image: Image = serde_json::from_str(TOOL_IMAGE).map_err(|error| format!("the tool image compiled into this agent is not an image: {error}"))?;
    // Where the image is fetched from: see the rules above.
    image.references = vec![Reference {
        registry: REGISTRY.to_owned(),
        name: REPOSITORY.to_owned(),
    }];
    Ok(Template {
        image,
        extra_memory: 0,
        extra_disk: 0,
        arguments: json!({ "superintelligence_agent_digest": own.digest }),
        provider: None,
        fuse_file_mounts: Vec::new(),
        fuse_directory_mounts: Vec::new(),
        agent_fuse_file_mounts: Vec::new(),
        agent_fuse_directory_mounts: Vec::new(),
        expose: Vec::new(),
    })
}
