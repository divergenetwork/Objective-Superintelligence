---
{
  "type": "tool",
  "name": "Objective-Superintelligence-Vote",
  "description": "Lets an agent vote on the structured decisions an Objective-Superintelligence agent puts to it.",
  "schema": {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "title": "Arguments",
    "description": "The tool takes no arguments: `{}`. Any member is refused.",
    "type": "object",
    "additionalProperties": false
  },
  "memory": 134217728,
  "disk": 268435456,
  "mode": "lazy",
  "scope": "instance",
  "api": true
}
---
# Objective-Superintelligence-Vote

Lets an agent vote on the structured decisions an
Objective-Superintelligence agent puts to it. Give it to every agent
you list there as a `voter`. A voter can be any agent that takes chat
messages and calls tools: it needs no support for structured
decisions.

## Setting it up

Make a tool template, and attach it to each agent that votes, or list
it in the `tools` of an agent template:

```json
{
  "image": {"digest": "sha256:<digest>",
            "references": [{"registry": "registry.diverge.network", "name": "diverge/objective-superintelligence-vote"}]},
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": {},
  "authorizer": "none"
}
```

- **`digest` is the one your Objective-Superintelligence agent names.**
  The agent's own page states the digest of the Vote tool it works
  with, and it finds no other.
- **It takes no arguments.**
- **`authorizer` can be `"none"`**: the tool asks your civilization for
  nothing.
- **One template does for every voter.** Each voter gets a Vote tool of
  its own from it.
- **A voter on another civilization** is given the tool there, from a
  template made there.
- **`extra_memory`**: a decision waits in the tool's memory, with its
  images, audio and files. Add memory if yours carry large ones.

## What a voter does with it

| tool, as the agent sees it | what it does |
|---|---|
| `objective-superintelligence-vote_get` | reads the next decision waiting for it |
| `objective-superintelligence-vote_vote` | answers that decision, with one pick for each question |

When a decision is put to a voter, the voter receives this chat
message, word for word:

```
<Objective-Superintelligence>
You have a new structured decision in the queue.
</Objective-Superintelligence>
```

- **The voter votes in the same turn.** One that ends its turn without
  voting is counted as not having answered.
- **The tools tell the voter how to read a decision and how to
  answer.** Its own prompt needs nothing about them, as long as it
  does not tell the voter to ignore such a message.
- **Only the voter reads and votes on the decisions put to it.**

## What it is allowed to do

Nothing: it makes no requests of your civilization.

The Objective-Superintelligence agent uses the tool's API by itself,
to hand it decisions and collect the votes: there is nothing in it for
you to call. Whoever is allowed `tools/api` on a voter's tool can put
decisions to that voter.

## What it keeps

Nothing lasting. A decision is held only while the agent waits for the
vote. One still waiting when the tool, the civilization or the provider
stops is lost, and the voter is counted as not having answered.

## If a voter's answer never counts

The agent's notification says why, for each agent it asked. For a voter:

| what it says | why | what to do |
|---|---|---|
| "it does not have the Vote tool this agent works with" | It was not given the tool, or was given one of another digest | Give it the tool, with the digest the agent's page names |
| "it stopped without voting" | It ended its turn without calling `vote` | Read its log; change its prompt so that it acts on the message |

Source: [github.com/divergenetwork/Objective-Superintelligence](https://github.com/divergenetwork/Objective-Superintelligence), in the folder [`Objective-Superintelligence-Vote`](https://github.com/divergenetwork/Objective-Superintelligence/tree/main/Objective-Superintelligence-Vote).
