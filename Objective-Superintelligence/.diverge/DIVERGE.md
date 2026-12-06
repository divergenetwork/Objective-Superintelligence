---
{
  "type": "agent",
  "name": "Objective-Superintelligence",
  "description": "Answers a structured decision with the weighted average of other agents' answers.",
  "schema": {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "title": "Arguments",
    "description": "The arguments the agent is made with: the agents every decision is\nput to, each with the weight its answer is averaged by.",
    "type": "object",
    "properties": {
      "agents": {
        "description": "The agents asked. At least one.",
        "type": "array",
        "items": {
          "$ref": "#/$defs/Agent"
        },
        "minItems": 1
      }
    },
    "additionalProperties": false,
    "required": [
      "agents"
    ],
    "$defs": {
      "Agent": {
        "description": "One agent asked, of one of two kinds. Internally tagged by `type`,\nsnake case: `\"structured_decision\"` or `\"voter\"`. Each kind takes\nits own members and no other.\n\nEither kind is named by the template it was made from and its\nindex among the agents made from that template, which together\nname it once and for all on the daemon that holds it, and carries\nthe weight its answer is averaged by.",
        "oneOf": [
          {
            "description": "An agent that takes structured decisions: the decision is sent\nto it as a message, and its answer is read from its log. It may\nbe on another daemon.",
            "type": "object",
            "properties": {
              "type": {
                "type": "string",
                "const": "structured_decision"
              },
              "template": {
                "description": "The agent's template, by id.",
                "type": "string"
              },
              "index": {
                "description": "The agent's index among the agents made from that template.",
                "type": "integer",
                "format": "uint64",
                "minimum": 0
              },
              "relay": {
                "description": "The daemon the agent is on, where it is not this one: the\nroute to it, as a request's `relay` is. The first ID is\nthis daemon's record of a remote daemon, and each ID after\nit is the record the daemon before it keeps of the next;\nthe agent is on the daemon the route ends at, and\n`template` and `index` are that daemon's. Left out for an\nagent on this daemon; never empty.",
                "type": "array",
                "items": {
                  "$ref": "#/$defs/DaemonId"
                },
                "minItems": 1
              },
              "weight": {
                "description": "How much this agent's answer counts beside the others': a\nnumber greater than zero. Only the proportions matter:\nweights of 1 and 3 average as weights of 0.25 and 0.75 do.",
                "type": "number",
                "format": "double",
                "exclusiveMinimum": 0
              }
            },
            "additionalProperties": false,
            "required": [
              "type",
              "template",
              "index",
              "weight"
            ]
          },
          {
            "description": "An agent that votes: it declares Objective-Superintelligence-Vote\nitself, is told that a decision waits in its queue there, reads\nit with `get` and answers it with `vote`. It may be on another\ndaemon, and votes through the Vote tool of the daemon it is on.",
            "type": "object",
            "properties": {
              "type": {
                "type": "string",
                "const": "voter"
              },
              "template": {
                "description": "The agent's template, by id.",
                "type": "string"
              },
              "index": {
                "description": "The agent's index among the agents made from that template.",
                "type": "integer",
                "format": "uint64",
                "minimum": 0
              },
              "relay": {
                "description": "The daemon the agent is on, where it is not this one: the\nroute to it, as a request's `relay` is. The first ID is\nthis daemon's record of a remote daemon, and each ID after\nit is the record the daemon before it keeps of the next;\nthe agent is on the daemon the route ends at, and\n`template` and `index` are that daemon's. Left out for an\nagent on this daemon; never empty.",
                "type": "array",
                "items": {
                  "$ref": "#/$defs/DaemonId"
                },
                "minItems": 1
              },
              "weight": {
                "description": "How much this agent's answer counts beside the others': a\nnumber greater than zero. Only the proportions matter:\nweights of 1 and 3 average as weights of 0.25 and 0.75 do.",
                "type": "number",
                "format": "double",
                "exclusiveMinimum": 0
              }
            },
            "additionalProperties": false,
            "required": [
              "type",
              "template",
              "index",
              "weight"
            ]
          }
        ]
      },
      "DaemonId": {
        "type": "string",
        "pattern": "^[0-9A-Za-z]{1,11}$",
        "description": "A remote daemon's record, by the hash of what it reaches and as whom: base62, the shortest form."
      }
    }
  },
  "memory": 134217728,
  "disk": 268435456,
  "mode": "lazy",
  "chat": false,
  "structured_decisions": {
    "prompt_modalities": {
      "image": true,
      "audio": true,
      "file": true
    },
    "instruction_modalities": {
      "image": true,
      "audio": true,
      "file": true
    },
    "choice_modalities": {
      "image": true,
      "audio": true,
      "file": true
    }
  }
}
---
# Objective-Superintelligence

Answers a structured decision with the weighted average of other
agents' answers. It takes structured decisions only: it has no chat.

Source: [github.com/divergenetwork/Objective-Superintelligence](https://github.com/divergenetwork/Objective-Superintelligence), in the folder [`Objective-Superintelligence`](https://github.com/divergenetwork/Objective-Superintelligence/tree/main/Objective-Superintelligence).

## Arguments

```json
{"agents": [
  {"type": "structured_decision", "template": "<agent template id>", "index": 1, "weight": 3},
  {"type": "structured_decision", "template": "<agent template id>", "index": 1, "weight": 1, "relay": ["<daemon id>"]},
  {"type": "voter", "template": "<agent template id>", "index": 2, "weight": 1},
  {"type": "voter", "template": "<agent template id>", "index": 3, "weight": 2, "relay": ["<daemon id>"]}
]}
```

The agents asked, each by its template and index, each with a `weight`
greater than zero. At least one. Only the proportions of the weights
matter. Each is of one of two kinds, named by `type`:

- **`structured_decision`**: an agent that takes structured decisions.
  The decision is sent to it as it came.
- **`voter`**: any agent that declares the
  Objective-Superintelligence-Vote tool itself, as "The Vote tool"
  below says. It is told that a decision waits in its queue, reads it
  with the tool's `get`, and answers with the tool's `vote`: one pick
  per question, counted as probability 1 for what it picked. It needs
  no support for structured decisions.

An agent of either kind on another daemon carries `relay`: the route to
that daemon, as every daemon request's `relay` is. The first id is this
daemon's record of a remote daemon (`daemons list`), and each id after
it is the record the daemon before it keeps of the next. `template` and
`index` are then the agent's on the daemon the route ends at. One on
this daemon has no `relay`: an empty one, or `null`, is refused, so
that one list of agents is one template. "Agents on another daemon"
below says what such an agent needs.

## What it does with a decision

1. Echoes the decision.
2. Asks every agent at once:
   - A structured decision agent is sent the decision as a message,
     and its answer is read as it gives it.
   - A voter has the decision put in its queue in the Vote tool of the
     daemon it is on, and, once it is there, is sent this chat message,
     word for word:

     ```
     <Objective-Superintelligence>
     You have a new structured decision in the queue.
     </Objective-Superintelligence>
     ```

     Its vote is waited for as long as it works on that message, and
     the moment the vote is in, the wait ends. If it goes idle without
     voting, or the message could not be sent, it has failed, and the
     decision is taken out of its queue. If the Vote tool does not take
     the decision, the voter is not told, and has failed.

   Nothing times a slow agent out: the decision is answered once every
   agent has answered or its run has ended.
3. Sends one notification listing every agent asked and whether its
   answer counted: see "The notification".
4. Leaves out every agent that failed, and every agent whose answers do
   not fit the questions (a question unanswered, an answer of the wrong
   type, options or levels that do not match the question's).
5. Answers each question with the average over the agents left, each
   weighed by its weight, the weights of those left re-normalised:
   - `noul`: the average `noul`;
   - `choice`: the average probability of each option;
   - `score`: the average probability of each level.

   It names no winning option and states no score. The daemon computes
   both from the averaged probabilities as it logs the answer: `choice`
   is the option with the highest probability (the alphabetically first
   on a tie), and `score` is the sum of each level's probability times
   its position, the first level counting 0.
6. If no agent is left, the run ends with a fatal notification, after
   the list, and no answer.

Each agent is shown a `choice` question's options in a random order of
its own, drawn for that agent and that question, so that no option is
favoured for being first; a voter is shown them so by `get`. The answers
are by option `value`, so they read the same whatever the order. A
`score` question's `levels` are never reordered: list them lowest
first.

## The notification

Before the answer, every run sends one notification, which is not
fatal. Its message is a JSON array with one entry per agent, in the
order of `agents`, and nothing around it:

```json
[{"type": "structured_decision", "template": "<agent template id>", "index": 1, "succeeded": true},
 {"type": "voter", "template": "<agent template id>", "index": 2, "relay": ["<daemon id>"], "succeeded": false}]
```

- `type`, `template`, `index` and `relay` are the agent's, as `agents`
  lists it. `relay` is there only for an agent that has one. The weight
  is not repeated.
- `succeeded` is `true` when the agent's answer counted in the average:
  it answered, and its answer fits every question. It is `false` when
  the agent refused the decision, could not be reached, its route could
  not be taken, it went idle without answering or voting, or its answer
  did not fit. Which of these is not said.

If no agent succeeded, the fatal notification follows the list, and
there is no answer.

## Modalities

Every modality is accepted, in the prompt, in the instructions and in
the choices: the decision is passed on as it came. A structured
decision agent that does not take a modality the decision uses refuses
it, and is left out as a failure. So is one whose route could not be
taken. A voter reads the decision as JSON, with each image, audio or
file as a part of its own, inside the quoted string it belongs to.

## The Vote tool

The voters' queues are kept by the Objective-Superintelligence-Vote
tool, an image of its own, published at
`registry.diverge.network/diverge/objective-superintelligence-vote`. It
takes no arguments.

Where at least one voter is on this daemon (has no `relay`), the agent
declares the tool as its one dependency:

```json
{"image": {"digest": "sha256:<the Vote tool image's digest>",
           "references": [{"registry": "registry.diverge.network", "name": "diverge/objective-superintelligence-vote"}]},
 "extra_memory": 0,
 "extra_disk": 0,
 "arguments": {}}
```

With no voter on this daemon, it declares no dependency.

The Vote tool's digest is fixed in this image: it is the one in
`Objective-Superintelligence/vote-image.json`, in the source this image
was released from. The declaration adds nothing to the memory and the
disk the tool's image says it needs, and names no provider, no mount
and nothing exposed. How the tool is kept is the tool image's own to
say: lazy, and one tool for every agent that declares this same
dependency.

Every voter, on this daemon or another, declares that same dependency
itself, member for member: the same image digest, no extra memory or
disk, `"arguments": {}`, and no provider, mount or exposure. On a
daemon, the tool is one for every agent that declares the same
dependency, so only then is the voter's tool the one its decisions are
queued in. `references` only says where the image is fetched from, and
is no part of what makes two declarations the same. A voter that does
not declare the tool, or declares it differently, fails every decision
it is listed in.

## Permissions

Declared at registration, from the arguments. Each grant is left out
when there is nothing for it:

```json
[
  {"agents": {"actions": ["message"], "within": {"agents": [{"template": "<agent template id>", "index": 1}]}}},
  {"daemons": {"actions": ["relay"], "within": {"ids": ["<daemon id>"]}}},
  {"dependency_tools": {"actions": ["api"], "within": "attached"}}
]
```

- `message` over agents lists every agent on this daemon, of either
  kind, once each: the structured decision agents asked, and the voters
  told.
- `relay` over remote daemons lists the first id of every `relay`, once
  each. It covers everything sent to an agent on another daemon: the
  messages, and a voter's requests to the Vote tool there. This daemon
  judges only that the agent may relay to that first daemon.
- `api` over dependency tools, within `attached`, reaches the Vote tool
  the agent declares. It is declared only with the tool.

## Agents on another daemon

A request to an agent with a `relay` is carried along the route, and
the daemon the route ends at judges it as the account that the last
record of the route names. On that daemon, that account needs:

- for a structured decision agent, `message` over it;
- for a voter, `message` over it, and `api` over the Vote tool there:
  the dependency tool of the voter's own declaration.

A voter there declares the same Vote tool as the one above, with
`"arguments": {}`, so that its decisions are queued in the tool it
reads them from. The Vote tool's template is then the same on both
daemons, and so is its id.
