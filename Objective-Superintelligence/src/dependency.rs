//! The Vote tool, as the agent declares it and as it names it.

use diverge_sdk::daemon::reference;
use diverge_sdk::shared::canonical;
use diverge_sdk::shared::containers::dependencies::Template;
use diverge_sdk::shared::containers::request::{Image, Reference};
use serde_json::json;
use sha2::{Digest as _, Sha256};

/// The image of the Objective-Superintelligence-Vote tool this agent
/// was built against: its digest, compiled in from `vote-image.json`
/// beside the crate. The digest is the image. A new release of the
/// tool is a new digest there, and a new build of this agent; the
/// tool's image holds nothing of this one, so the tool is released
/// first.
const VOTE_IMAGE: &str = include_str!("../vote-image.json");

/// Diverge's own registry, as an image reference names it.
const REGISTRY: &str = "registry.diverge.network";

/// Where the Vote tool's releases are published there.
const REPOSITORY: &str = "diverge/objective-superintelligence-vote";

/// The Vote tool: the template the agent declares it by, and the name
/// its API requests reach it by.
pub struct Vote {
    /// The dependency, as the registration declares it.
    pub template: Template,
    /// The tool, as the daemon's requests name it: the template's id,
    /// shared by every agent that declares the template.
    pub reference: reference::Dependency,
}

/// The Vote tool, of the image compiled in: its template and its
/// name, made once, at the registration. The rules:
///
/// 1. **The template is the image and nothing else**: `{image,
///    extra_memory: 0, extra_disk: 0, arguments: {}}`. The tool takes
///    no argument, and this declaration adds nothing to the memory or
///    the disk its image says it needs, and names no provider, no
///    mount and nothing exposed. How the tool is kept running and how
///    far it is shared are its image's own to say: lazy, and one tool
///    for every agent that declares this same template.
/// 2. **The image is named with where its release is published**,
///    [`REGISTRY`] and [`REPOSITORY`], so that any provider that pulls
///    from Diverge's registry fetches it by its digest, and no host
///    has to hold it beforehand. The reference locates and does not
///    identify: a registry that does not hold that digest serves
///    nothing.
/// 3. **The name is the template's id**, as the daemon makes it: the
///    lowercase hexadecimal SHA-256 of the canonical bytes of the
///    template as it is hashed, its image's references absent. The
///    tool is of scope `template`, so it is the template's, and its
///    owner is [`reference::Owner::Template`].
/// 4. **One id on every daemon.** A voter on another daemon declares
///    the same template there, member for member, so the same id
///    names the tool it votes through, and an API request relayed
///    there names it so.
pub fn vote() -> Result<Vote, String> {
    let mut image: Image = serde_json::from_str(VOTE_IMAGE).map_err(|error| format!("the Vote tool image compiled into this agent is not an image: {error}"))?;
    // Rule 2.
    image.references = vec![Reference {
        registry: REGISTRY.to_owned(),
        name: REPOSITORY.to_owned(),
    }];
    // Rule 1.
    let template = Template {
        image,
        extra_memory: 0,
        extra_disk: 0,
        arguments: json!({}),
        provider: None,
        fuse_file_mounts: Vec::new(),
        fuse_directory_mounts: Vec::new(),
        agent_fuse_file_mounts: Vec::new(),
        agent_fuse_directory_mounts: Vec::new(),
        expose: Vec::new(),
    };
    // Rules 3 and 4.
    let bytes = canonical::bytes(&template.hashed()).map_err(|error| format!("the Vote tool's template does not serialize: {error}"))?;
    let id: String = Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(Vote {
        template,
        reference: reference::Dependency {
            template: id,
            owner: reference::Owner::Template,
        },
    })
}
