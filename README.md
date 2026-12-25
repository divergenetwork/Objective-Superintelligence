<p align="center">
  <img src="OBJSI_DARK.png" alt="Objective Superintelligence" width="320">
</p>

# Objective-Superintelligence

An agent for [Diverge](https://github.com/divergenetwork/Diverge) that
answers a structured decision by asking other agents the same decision
and averaging what they say, each weighed by a weight you give it.

Two container images, built from the two folders here. Each has a page
of its own that says how to set it up and use it:

| image | what it is |
|---|---|
| [`Objective-Superintelligence`](Objective-Superintelligence/.diverge/DIVERGE.md) | The agent. You give it a list of agents and a weight for each, on its own civilization or on others. It takes structured decisions only, no chat. |
| [`Objective-Superintelligence-Vote`](Objective-Superintelligence-Vote/.diverge/DIVERGE.md) | The Vote tool. You give it to any agent that is to vote: with it, an agent that takes no structured decisions can still be asked. It takes no arguments. |

## How a decision is answered

1. You send the agent a structured decision: a prompt and questions of
   type `noul`, `choice` or `score`.
2. The agent asks every agent in its list at once:
   - an agent that takes structured decisions is sent the decision as
     it came;
   - a voter is told that a decision is waiting, reads it with the Vote
     tool and votes: one pick for each question.
3. The agent says which agents' answers counted, and answers each
   question with the average of those, each weighed by its weight.

Nothing is timed: the decision is answered once every agent has
answered or stopped. An agent that could not be reached, did not
answer, or whose answers do not fit the questions is left out, and if
none is left there is no answer.

## Images

What follows is for building and releasing the images. Using them
takes nothing below this line but the table of digests.

The agent's image holds the Vote tool's digest, `VOTE_DIGEST` in
`Objective-Superintelligence/src/dependency.rs`, and declares the tool
by it. The Vote tool's image holds nothing of the agent, and takes no
argument. So the Vote tool is built and released first, and the agent
second.

| image | registry repository | version | digest |
|---|---|---|---|
| `Objective-Superintelligence-Vote` | `registry.diverge.network/diverge/objective-superintelligence-vote` | 1.0.4 | `sha256:65d9d005007efb840a49094e62945e852f8c2970914ea16f2349a27c00465764` |
| `Objective-Superintelligence` | `registry.diverge.network/diverge/objective-superintelligence` | 1.0.4 | `sha256:55a584b12746a0b51dcce883fb91f32b8290f5ac996d2c91de47ba394310330c` |

The agent 1.0.3 is built with the Vote tool 1.0.3. Both are built for
Diverge 1.1.1. A voter is given the Vote tool of the digest its agent's
image names.

A digest is only usable on a provider whose Store holds that image, or
that can fetch it. The agent names the Vote tool's registry repository
beside its digest, so a provider that does not hold the tool pulls it
from there. On another host, build both.

## Building

Each folder is a Rust crate with its own `Containerfile`, whose build
context is that folder. The crates take the Diverge SDK from
crates.io, so a build needs the network and nothing beside its folder.
Build the Vote tool first, with Diverge itself:

```bash
diverge run images build '{"provider": <provider identity>,
  "containerfile": "<the text of Objective-Superintelligence-Vote/Containerfile>",
  "context": {"volume": "<a volume holding this repository>", "path": ["Objective-Superintelligence-Vote"]},
  "platforms": ["linux/amd64"]}'
# … {"built":{"digest":"sha256:…","bytes":…}}
```

Put that digest in `VOTE_DIGEST`, in
`Objective-Superintelligence/src/dependency.rs`, and build the agent
the same way with `"path": ["Objective-Superintelligence"]`. The agent's digest is
what an agent template names as its image, and the Vote tool's is what
each of its voters is given.

## Releasing

The two images are published at:

| image | where |
|---|---|
| The Vote tool | `registry.diverge.network/diverge/objective-superintelligence-vote` |
| The agent | `registry.diverge.network/diverge/objective-superintelligence` |

Each is built for `linux/amd64` and `linux/arm64`, and tagged with the
`version` of its own `Cargo.toml` and with `latest`.

The release also tells the registry which version of Diverge the image
is built for: the version of the `diverge-sdk` dependency in the
image's own `Cargo.toml`. The dependency must name one version, as
`"1.0.4"` or `{ version = "1.0.4" }` do: a range, or a `git` or `path`
dependency with no version, stops the run before the build.

No secret is stored in this repository. Before the first release, both
registry repositories must exist at `registry.diverge.network`, each
with this GitHub repository added under its Publishers: a publisher
pushes to a repository, and makes none. A run proves to
`identity.diverge.network` which repository it is, and is given a
token for the registry that lasts an hour. A run whose repository is
not there, or does not list this one, stops before the build.

A release is run by hand, on GitHub under Actions, and the Vote tool is
released first, because the agent holds the Vote tool's digest:

1. Run **release vote**. Its summary states the Vote tool image's
   digest.
2. Put that digest in `VOTE_DIGEST`, in
   `Objective-Superintelligence/src/dependency.rs`, and in the
   tool template the agent's own `DIVERGE.md` shows, and commit. Where
   the Vote tool is published is in the agent's code, which names
   `registry.diverge.network/diverge/objective-superintelligence-vote`
   beside the digest when it declares the tool.

3. Run **release agent**. Its summary states the agent image's digest,
   which is what an agent template names.
4. State both digests under "Images" above.

To release a new version of either, change the `version` in its
`Cargo.toml` and commit first. A version released again takes its tag:
the tag then names the new image, and the old one is still there by
its digest.

A new release of the Vote tool is a new digest, and so a new tool, with
queues of its own. It reaches agents only through a new release of the
agent built with it, and a voter listed by an agent of that new image
is given the new digest's tool.

Each image carries the project's icon, at 512 and at 64 pixels, as
`.diverge/icon-512.png` and `.diverge/icon-64.png` in its folder. Both
are made from `OBJSI_DARK.png`.

## License

[MIT](LICENSE), © Objective Artificial Intelligence, Inc.
