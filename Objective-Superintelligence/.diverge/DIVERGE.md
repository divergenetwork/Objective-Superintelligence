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

Skip this with no voters. Make the tool's template once:

```bash
diverge run tools templates create '{
  "image": {"digest": "sha256:65d9d005007efb840a49094e62945e852f8c2970914ea16f2349a27c00465764",
            "references": [{"registry": "registry.diverge.network", "name": "diverge/objective-superintelligence-vote"}]},
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": {}
}'
# {"created":"<tool template id>"}
```

Then give it to each voter:

```bash
diverge run agents edit '{"agent":{"name":"<voter>"},"patch":[{"op":"add","path":"/tools/<tool template id>","value":{}}]}'
```

- **Copy the template as it is, and add nothing.** The agent and its
  voters share one Vote tool, and they share it only when the template
  is the same. A voter given another digest, extra memory or disk, or
  a mount finds nothing to vote on.
- **Only the voters are given the tool.** The agent takes it for
  itself.

### 2. Write the arguments

```json
{"agents": [
  {"type": "structured_decision", "template": "<agent template id>", "index": 0, "weight": 3},
  {"type": "voter", "template": "<agent template id>", "index": 0, "weight": 1},
  {"type": "voter", "template": "<agent template id>", "index": 1, "weight": 1}
]}
```

| member | what it is |
|---|---|
| `type` | `structured_decision` or `voter`, as above |
| `template`, `index` | which agent. `diverge run agents list` shows both for every agent |
| `weight` | how much its answer counts: a number greater than zero. Only the proportions matter: 1 and 3 count as 0.25 and 0.75 do |
| `relay` | only for an agent on another civilization: see "Agents on another civilization" |

List at least one agent.

### 3. Make the agent

```bash
diverge run agents templates create '{
  "image": {"digest": "sha256:<this image's digest>",
            "references": [{"registry": "registry.diverge.network", "name": "diverge/objective-superintelligence"}]},
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": {"agents": [ … ]}
}'
# {"created":"<agent template id>"}
diverge run agents create '{"template":"<agent template id>","name":"<name>"}'
```

To change who is asked, or a weight, make a new template and a new
agent from it.

## Using it

Send it a structured decision, as to any agent that takes them:

```bash
diverge run agents message '{"agent":{"name":"<name>"},"type":"structured_decisions","watch":true,
  "content":[{"type":"text","text":"Review this pull request."}],
  "questions":[
    {"id":"verdict","type":"choice","instructions":[{"type":"text","text":"What should happen?"}],
     "options":[{"value":"merge"},{"value":"revise"}]}
  ]}'
```

It asks every agent at once, and answers when all of them have
answered or stopped. Two things come back, in this order:

1. **A notification listing every agent asked**, in the order of your
   arguments, and whether its answer counted:

   ```json
   [{"type": "structured_decision", "template": "<agent template id>", "index": 0, "succeeded": true},
    {"type": "voter", "template": "<agent template id>", "index": 1, "succeeded": false}]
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
- **An agent's answer does not count** when it could not be reached,
  refused the decision, stopped without answering or voting, or gave
  answers that do not fit the questions. The others are averaged
  without it. The notification does not say which of these it was: the
  agent's own log does.
- **If no answer counts, there is no answer**, and the run ends with an
  error.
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

It asks for exactly what reaching the agents you listed takes:

- to message each agent you listed on this civilization;
- to relay to each civilization a `relay` begins with;
- to use the API of the Vote tool it has, when a voter is on this
  civilization.

## Agents on another civilization

An agent on another civilization carries `relay`, the route to that civilization,
written as in any request: the id of this civilization's record of it
(`diverge run civilizations list`), then, for a civilization beyond it, the ids on
the way. `template` and `index` are then the agent's on that civilization.

```json
{"type": "voter", "template": "<agent template id>", "index": 2, "weight": 1, "relay": ["<civilization id>"]}
```

On that civilization:

- **A voter is given the Vote tool there**, by step 1, run on that
  civilization.
- **The account this civilization connects as needs these grants**: to
  message each agent listed, and, for voters, to use the Vote tool's
  API.

  ```json
  {"agents": {"actions": ["message"], "within": {"agents": [{"template": "<agent template id>", "index": 2}]}}}
  {"tools": {"actions": ["api"], "within": {"tools": [{"template": "<tool template id>", "owner": "template"}]}}}
  ```

## What it keeps

Nothing. Every decision is put to the agents afresh.

## If an agent's answer never counts

| which agent | why | what to do |
|---|---|---|
| a `voter` | It does not have the Vote tool, or has it from another template | Step 1 again, exactly as written |
| a `voter` | It ends its turn without voting | Read its log; change its prompt so that it acts on the message |
| a `structured_decision` agent | Its image does not take structured decisions, or not the images, audio or files this one carries | List it as a `voter` instead, and give it the Vote tool |
| one on another civilization | The account this civilization connects as lacks a grant there | Give it the two grants above |

If the agent itself does not start, the error names what is wrong in
its arguments: no agent listed, a weight that is not greater than zero,
an empty `relay`, or a member it does not take.

Source: [github.com/divergenetwork/Objective-Superintelligence](https://github.com/divergenetwork/Objective-Superintelligence), in the folder [`Objective-Superintelligence`](https://github.com/divergenetwork/Objective-Superintelligence/tree/main/Objective-Superintelligence).
