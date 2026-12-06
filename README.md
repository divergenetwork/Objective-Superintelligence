<p align="center">
  <img src="OBJSI_DARK.png" alt="Objective Superintelligence" width="320">
</p>

# Objective-Superintelligence

An agent for [Diverge](https://github.com/divergenetwork/Diverge) that
answers a structured decision by asking other agents the same decision
and averaging what they say, each weighed by a weight you give it.

Two container images, built from the two folders here:

| image | what it is |
|---|---|
| [`Objective-Superintelligence`](Objective-Superintelligence/.diverge/DIVERGE.md) | The agent. Made with a list of agents and a weight for each, on its own daemon or on others. Takes structured decisions only, no chat. It asks every agent itself. |
| [`Objective-Superintelligence-Vote`](Objective-Superintelligence-Vote/.diverge/DIVERGE.md) | The Vote tool: the dependency tool a voter declares. Takes no arguments. It keeps each voter's queue of decisions, and serves every agent that declares it `get` and `vote` on its own queue. The agent puts each decision in a voter's queue, and waits for its vote, in one request to its API, `POST /api`. |

## How a decision is answered

1. You send the agent a structured decision: a prompt and questions of
   type `noul`, `choice` or `score`.
2. The agent echoes it, then asks every agent in its list at once,
   itself, through its daemon:
   - A **structured decision agent** is sent the decision as a
     message, and its answer is read as it gives it.
   - A **voter** has the decision put in its queue in the Vote tool of
     the daemon it is on, by one request to the tool's API,
     `POST /api`. The tool sends its answer's head, `200`, only once
     the decision is in the queue, and only then does the agent send
     the voter a chat message, word for word:

     ```
     <Objective-Superintelligence>
     You have a new structured decision in the queue.
     </Objective-Superintelligence>
     ```

     The voter reads the decision with the tool's `get` and answers it
     with `vote`: one pick per question, counted as probability 1 for
     what it picked. The vote comes back to the agent as the body of
     that same answer, `{"answers": {…}}`, which then ends. If the
     voter goes idle without voting, the agent drops the request, and
     dropping it is the cancellation: the tool takes the decision out
     of the voter's queue, and the voter has failed. A voter whose
     decision the tool refuses has failed too, and is not told; so has
     one whose answer ends with no vote in it.

   Nothing times a slow agent out: the decision is answered once every
   agent has answered or its run has ended.
3. The agent sends one notification, not fatal, listing every agent
   asked, in the order of its arguments, and whether its answer
   counted:

   ```json
   [{"type": "structured_decision", "template": "<agent template id>", "index": 1, "succeeded": true},
    {"type": "voter", "template": "<agent template id>", "index": 2, "relay": ["<daemon id>"], "succeeded": false}]
   ```

   `succeeded` is `true` when the agent answered and its answer fits
   every question. `relay` is there only for an agent that has one.
4. Agents that failed, or whose answers do not fit the questions, are
   left out.
5. The agent answers each question with the weighted average of the
   rest, their weights re-normalised: probabilities only. The daemon
   adds the winning `choice` and the `score` when it logs the answer.
   If no agent is left, a fatal notification follows the list, and
   there is no answer.

Each agent is shown a `choice` question's options in a random order of
its own, so that no option is favoured for being first.

## Making one

The agent's template arguments list the agents to ask, each by its
kind, the id of the template it was made from and its index, with its
weight:

```json
{"agents": [
  {"type": "structured_decision", "template": "<agent template id>", "index": 1, "weight": 3},
  {"type": "structured_decision", "template": "<agent template id>", "index": 1, "weight": 1, "relay": ["<daemon id>"]},
  {"type": "voter", "template": "<agent template id>", "index": 2, "weight": 1},
  {"type": "voter", "template": "<agent template id>", "index": 3, "weight": 2, "relay": ["<daemon id>"]}
]}
```

There are two kinds:

- A `structured_decision` agent accepts structured decisions itself.
  It may be another Objective-Superintelligence agent.
- A `voter` is any agent that declares the Vote tool as a dependency,
  as "A voter" below says. It needs no support for structured
  decisions.

A weight is any number greater than zero. Only the proportions of the
weights matter.

An agent of either kind on another daemon is listed with the route to
that daemon, `relay`: the ids of the remote daemons to go through, the
first one this daemon's record of a remote daemon (`daemons list`), as
any relayed request names them. Its template and index are then the
ones it has on the daemon the route ends at. An agent on this daemon
has no `relay`; an empty one, or `null`, is refused.

The agent declares everything it needs itself, from its arguments.
You do not create or attach anything for it:

- the Vote tool as its one dependency, only where at least one voter
  is on this daemon;
- `message` over the agents on this daemon, of either kind;
- `relay` over the first daemon of every route;
- `api` over the Vote tool it declares, only with the tool.

### A voter

A voter declares the Vote tool as a dependency, exactly as the agent
does:

```json
{"image": {"digest": "sha256:<the Vote tool image's digest>",
           "references": [{"registry": "registry.diverge.network", "name": "diverge/objective-superintelligence-vote"}]},
 "extra_memory": 0,
 "extra_disk": 0,
 "arguments": {}}
```

The digest is the one the agent image was built with: see "Images"
below. The tool is one for every agent that declares the same
dependency, member for member: the same digest, no extra memory or
disk, `"arguments": {}`, and no provider, mount or exposure. Only then
does the voter read the queue the agent puts its decisions in.
`references` only says where the image is fetched from, and is no part
of what makes two declarations the same. A voter that does not declare
the tool, or declares it differently, fails every decision it is listed
in.

What a voter sees, and what `get` and `vote` take and return, is in
[the Vote tool's document](Objective-Superintelligence-Vote/.diverge/DIVERGE.md).

### Agents on another daemon

A request to an agent with a `relay` is carried along the route, and
the daemon the route ends at judges it as the account that the route's
last record names. On that daemon, that account needs:

- for a structured decision agent, `message` over it;
- for a voter, `message` over it, and `api` over the Vote tool there:
  the dependency tool of the voter's own declaration.

A voter there declares the same Vote tool, with `"arguments": {}`, on
its own daemon, and the agent's request to the tool, `POST /api`, is
carried to it along the same route as the message. The Vote tool's template is then
the same on both daemons, and so is its id. Where every voter is on
another daemon, the agent declares no Vote tool on its own.

## Images

The agent's image holds the Vote tool's digest, in
`Objective-Superintelligence/vote-image.json`, and declares the tool
from it. The Vote tool's image holds nothing of the agent, and takes no
argument. So the Vote tool is built and released first, and the agent
second.

| image | registry repository | version | |
|---|---|---|---|
| `Objective-Superintelligence-Vote` | `registry.diverge.network/diverge/objective-superintelligence-vote` | 1.0.0 | not released yet |
| `Objective-Superintelligence` | `registry.diverge.network/diverge/objective-superintelligence` | 1.0.0 | not released yet |

Once they are released, the digest of each release is stated here,
the Vote tool's beside the agent image built with it. A voter declares
the Vote tool digest of the agent image it is listed by.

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

Put that digest in `Objective-Superintelligence/vote-image.json`,
which is compiled into the agent, and build the agent the same way
with `"path": ["Objective-Superintelligence"]`. The agent's digest is
what an agent template names as its image, and the Vote tool's is what
each of its voters declares.

As committed, `Objective-Superintelligence/vote-image.json` holds a
digest of zeros, since no Vote tool is released yet. Until it is set,
an agent built with it declares a Vote tool image no registry holds.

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
`"1.0.3"` or `{ version = "1.0.3" }` do: a range, or a `git` or `path`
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
2. Put that digest in `Objective-Superintelligence/vote-image.json`,
   and commit:

   ```json
   {
     "digest": "sha256:…"
   }
   ```

   Where the Vote tool is published is in the agent's code, which
   names `registry.diverge.network/diverge/objective-superintelligence-vote`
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
declares the new digest.

Each image carries the project's icon, at 512 and at 64 pixels, as
`.diverge/icon-512.png` and `.diverge/icon-64.png` in its folder. Both
are made from `OBJSI_DARK.png`.
