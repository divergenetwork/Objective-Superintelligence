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
  "scope": "template",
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

The tool takes no arguments. Make its template once:

```bash
diverge run tools templates create '{
  "image": {"digest": "sha256:<digest>",
            "references": [{"registry": "registry.diverge.network", "name": "diverge/objective-superintelligence-vote"}]},
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": {}
}'
# {"created":"<tool template id>"}
```

Then give it to each agent that votes:

```bash
diverge run agents edit '{"agent":{"name":"<voter>"},"patch":[{"op":"add","path":"/tools/<tool template id>","value":{}}]}'
```

- **Use the digest your Objective-Superintelligence agent names.** The
  agent's own page states the digest of the Vote tool it works with.
- **Copy the template as it is, and add nothing.** The agent and its
  voters share one Vote tool, and they share it only when the template
  is the same. A voter given another digest, extra memory or disk, or
  a mount finds nothing to vote on.
- **A voter on another civilization** is given the tool the same way, on its
  own civilization.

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
- **Each voter reads only the decisions put to it.**

## What it is allowed to do

Nothing: it asks the civilization for no permissions.

It has an API, which the Objective-Superintelligence agent uses by
itself to hand it decisions and collect the votes. There is nothing in
it for you to call.

## What it keeps

Nothing lasting. A decision is held only while the agent waits for the
vote. A vote still waited for when the civilization or the provider restarts
is lost, and the voter is counted as not having answered.

## If a voter's answer never counts

| what you see | why | what to do |
|---|---|---|
| The voter says it has no such tool | It was not given the Vote tool | Give it the tool, as above |
| The voter reads its queue and finds it empty | Its Vote tool is not the agent's: the template differs | Make the template again, exactly as above, with the digest the agent's page names |
| The voter replies in words and never votes | It ended its turn without calling `vote` | Read its log; change its prompt so that it acts on the message |

Source: [github.com/divergenetwork/Objective-Superintelligence](https://github.com/divergenetwork/Objective-Superintelligence), in the folder [`Objective-Superintelligence-Vote`](https://github.com/divergenetwork/Objective-Superintelligence/tree/main/Objective-Superintelligence-Vote).
