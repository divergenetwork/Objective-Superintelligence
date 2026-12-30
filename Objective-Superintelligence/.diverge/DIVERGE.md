---
{
  "type": "agent",
  "name": "Objective-Superintelligence",
  "description": "Answers a structured decision with the weighted average of other agents' answers.",
  "schema": {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "title": "Arguments",
    "description": "The agents every decision is put to, each with the weight its\nanswer counts by.",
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
        "description": "One agent asked. `type` says how it is asked: `structured_decision`\nor `voter`.",
        "oneOf": [
          {
            "description": "An agent that answers structured decisions itself. The decision\nis sent to it as it came.",
            "type": "object",
            "properties": {
              "type": {
                "type": "string",
                "const": "structured_decision"
              },
              "template": {
                "description": "The agent's template id.",
                "type": "string"
              },
              "index": {
                "description": "The agent's index.",
                "type": "integer",
                "format": "uint64",
                "minimum": 0
              },
              "relay": {
                "description": "Only for an agent on another civilization: the route to that\ncivilization, written as a request's `relay` is. `template` and\n`index` are then the agent's on that civilization. Leave it out\nfor an agent on this civilization.",
                "type": "array",
                "items": {
                  "$ref": "#/$defs/CivilizationId"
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
            "description": "An agent that votes with the Objective-Superintelligence-Vote\ntool, which it must have. It is told that a decision is waiting,\nreads it with the tool's `get` and answers it with `vote`. It\nneeds no support for structured decisions.",
            "type": "object",
            "properties": {
              "type": {
                "type": "string",
                "const": "voter"
              },
              "template": {
                "description": "The agent's template id.",
                "type": "string"
              },
              "index": {
                "description": "The agent's index.",
                "type": "integer",
                "format": "uint64",
                "minimum": 0
              },
              "relay": {
                "description": "Only for an agent on another civilization: the route to that\ncivilization, written as a request's `relay` is. `template` and\n`index` are then the agent's on that civilization. Leave it out\nfor an agent on this civilization.",
                "type": "array",
                "items": {
                  "$ref": "#/$defs/CivilizationId"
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
      "CivilizationId": {
        "description": "A remote civilization's record, by the hash of what it reaches and as whom: base62, the shortest form.",
        "type": "string",
        "pattern": "^[0-9A-Za-z]{1,11}$"
      }
    }
  },
  "memory": 100663296,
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

Answers a structured decision by putting it to other agents and
averaging what they say, each weighed by a weight you give it. It takes
structured decisions only: it has no chat.

## Before you start

The agents it asks must already exist. Each is asked in one of two
ways, and you say which:

| `type` | which agents | how it is asked |
|---|---|---|
| `structured_decision` | one whose image takes structured decisions | it is sent the decision as it came |
| `voter` | any agent that takes chat messages and calls tools | it reads the decision and votes with the Vote tool, which you give it |

## Setting it up

### 1. Give each voter the Vote tool

Skip this with no voters. Make a tool template of
[`objective-superintelligence-vote`](https://diverge.network/registry/diverge/objective-superintelligence-vote),
and attach it to each voter, or list it in the `tools` of a voter's
agent template:

```json
{
  "image": {"digest": "sha256:65d9d005007efb840a49094e62945e852f8c2970914ea16f2349a27c00465764",
            "references": [{"registry": "registry.diverge.network", "name": "diverge/objective-superintelligence-vote"}]},
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": {},
  "authorizer": "none"
}
```

- **Keep this digest.** The agent finds a voter's Vote tool by it, and
  finds no other. The rest of the template is yours to change.
- **One template does for every voter.** Each gets a Vote tool of its
  own from it.
- **Only the voters need the tool**, and one given it later votes from
  the next decision on. Of several that a voter has, the one made last is
  used.

### 2. Make the agent

Make an agent template, and an agent from it:

```json
{
  "type": "agent",
  "image": {"digest": "sha256:<this image's digest>",
            "references": [{"registry": "registry.diverge.network", "name": "diverge/objective-superintelligence"}]},
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": {
    "agents": [
      {"type": "structured_decision", "template": "<agent template id>", "index": 0, "weight": 3},
      {"type": "voter", "template": "<agent template id>", "index": 0, "weight": 1},
      {"type": "voter", "template": "<agent template id>", "index": 1, "weight": 1}
    ]
  },
  "authorizer": "admin",
  "tools": []
}
```

`agents` lists at least one agent, each with:

| member | what it is |
|---|---|
| `type` | `structured_decision` or `voter`, as above |
| `template`, `index` | which agent |
| `weight` | how much its answer counts: a number greater than zero. Only the proportions matter: 1 and 3 count as 0.25 and 0.75 do |
| `relay` | only for an agent on another civilization: see [Agents on another civilization](#agents-on-another-civilization) |

- **`authorizer`** must let the agent reach the agents it asks: see
  [What it is allowed to do](#what-it-is-allowed-to-do).
- **`tools` stays empty**: the agent runs no model, and uses none.
- **To change who is asked, or a weight**, make a new template and a new
  agent from it.

## Using it

Send it a structured decision, as to any agent that takes them.

It asks every agent at once, and answers when all of them have
answered or stopped. Two things come back, in this order:

1. **A notification listing every agent asked**, in the order of your
   arguments, whether its answer counted, and if not, why:

   ```json
   [{"type": "structured_decision", "template": "<agent template id>", "index": 0, "succeeded": true},
    {"type": "voter", "template": "<agent template id>", "index": 1, "succeeded": false,
     "error": "it stopped without voting"}]
   ```

2. **The answer**: for each question, the average of the answers that
   counted, each weighed by its weight.

   | question | the answer is |
   |---|---|
   | `noul` | the average |
   | `choice` | a probability for each option |
   | `score` | a probability for each level |

   The agent's log then shows the option with the highest probability,
   and the score those probabilities give.

What to know:

- **Nothing is timed.** A slow agent holds the answer back for as long
  as it takes.
- **Decisions sent together are worked on together.** Each is answered
  as soon as its own agents have answered, whatever order that is.
- **An agent whose answer does not count is left out**, and the others
  are averaged without it.
- **If no answer counts, there is no answer**, and the run ends with an
  error that says why, for each agent.
- **A request that an authorizer refuses is not made again** for that
  decision. One that it could not decide on is made once more.
- **A voter gives one pick for each question**, which counts as
  probability 1 for what it picked.
- **A voter is told of a decision by this chat message**, word for
  word:

  ```
  <Objective-Superintelligence>
  You have a new structured decision in the queue.
  </Objective-Superintelligence>
  ```

- **Each agent sees a `choice` question's options in an order of its
  own.** List a `score` question's levels lowest first: their order is
  kept.
- **A decision may carry images, audio and files.** An agent that does
  not take one of them refuses the decision, and its answer does not
  count.

## What it is allowed to do

What its template's `authorizer` allows. It makes these requests, about
the agents you listed and no others, and gives a justification with
each:

| request | what for |
|---|---|
| `agents/message`, to each `structured_decision` agent | to have it answer the decision |
| `tools/list`, of each voter's tools | to find its Vote tool |
| `tools/api`, to each voter's Vote tool | to put the decision in its queue, and get its vote |
| `agents/message`, to each voter | to tell it that a decision is waiting |

`"admin"` allows them, and everything else on your civilization. To allow
it only these, name an authorizer tool of yours that does. With `"none"`
the agent can ask nobody, and answers nothing.

## Agents on another civilization

An agent on another civilization carries `relay`, the route to that civilization,
written as in any request: the id of this civilization's record of it, then,
for a civilization beyond it, the ids on the way. `template` and `index` are
then the agent's on that civilization.

```json
{"type": "voter", "template": "<agent template id>", "index": 2, "weight": 1, "relay": ["<civilization id>"]}
```

- **This agent's `authorizer`** must allow the requests above with that
  `relay`.
- **On that civilization**, so must the authorizer of the account this
  civilization connects as.
- **A voter is given the Vote tool there**, from a template made there with
  the same digest.

## What it keeps

Nothing. Every decision is put to the agents afresh.

## If an agent's answer never counts

The notification says why:

| what it says | why | what to do |
|---|---|---|
| "not authorized to…", and what the authorizer said | An authorizer does not allow that request: this agent's, or on another civilization that of the account it is reached as | Allow it there |
| "it does not have the Vote tool this agent works with" | The voter was not given the tool, or was given one of another digest. The same is said of a voter that does not exist | Step 1, with the digest exactly as written |
| "it stopped without voting" | The voter ended its turn without voting | Read its log; change its prompt so that it acts on the message |
| "it takes no structured decisions", or "it does not take images…" | Its image does not | List it as a `voter` instead, and give it the Vote tool |
| "it takes no chat messages" | A voter must | List it as a `structured_decision` agent, if its image takes those |

If the agent itself does not start, the error names what is wrong in
its arguments: no agent listed, a weight that is not greater than zero,
an empty `relay`, or a member it does not take.

Source: [github.com/divergenetwork/Objective-Superintelligence](https://github.com/divergenetwork/Objective-Superintelligence), in the folder [`Objective-Superintelligence`](https://github.com/divergenetwork/Objective-Superintelligence/tree/main/Objective-Superintelligence).
