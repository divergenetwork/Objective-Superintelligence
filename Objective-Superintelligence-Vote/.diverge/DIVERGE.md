---
{
  "type": "tool",
  "name": "Objective-Superintelligence-Vote",
  "description": "Keeps each voter's queue of the structured decisions an Objective-Superintelligence agent puts to it, and takes its votes.",
  "schema": {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "title": "Arguments",
    "description": "The arguments the tool is made with: none. Any member is refused.\n\nThe tool is one for every agent that declares its image the same\nway, and it takes no argument, so every agent that declares it\nwith `{}` shares one tool, and one set of queues.",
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

The tool an Objective-Superintelligence agent's voters vote through.
It keeps each voter's queue of the structured decisions the agent puts
to it, and serves every agent that declares it two tools: `get`, to
read the next decision in its queue, and `vote`, to answer it.

Source: [github.com/divergenetwork/Objective-Superintelligence](https://github.com/divergenetwork/Objective-Superintelligence), in the folder [`Objective-Superintelligence-Vote`](https://github.com/divergenetwork/Objective-Superintelligence/tree/main/Objective-Superintelligence-Vote).

## Arguments

None:

```json
{}
```

Any member is refused.

## Declaring it

A voter is an ordinary agent whose program declares this tool as a
dependency:

```json
{"image": {"digest": "sha256:<this image's digest>",
           "references": [{"registry": "registry.diverge.network", "name": "diverge/objective-superintelligence-vote"}]},
 "extra_memory": 0,
 "extra_disk": 0,
 "arguments": {}}
```

`references` says where the image is fetched from, so that a provider
that does not hold it pulls it from Diverge's registry. It locates the
image and does not identify it, and is no part of what makes two
declarations the same.

The tool is one for every agent that declares the same dependency, and
a dependency is the same when every member of it is: the image's
digest, the two extras, the arguments, and no provider, mount or
exposure. The Objective-Superintelligence agent declares exactly this,
so a voter that declares it reads the queue the agent's decisions are
put in. A voter that declares anything else has another tool, with
another queue, and no decision reaches it. An agent that does not
declare the tool, or declares it differently, fails every decision it
is put to as a voter. A voter needs no support for structured
decisions.

A voter on another daemon than the agent's declares the tool the same
way, on its own daemon. What the agent needs there is stated in the
agent's own document.

This document cannot state its own image's digest. The digest of each
release, and the agent image that goes with it, are stated in the
repository's README.

## What a voter sees

When the agent puts a decision to a voter:

1. The decision is put in the voter's queue.
2. The agent sends the voter this chat message, word for word:

   ```
   <Objective-Superintelligence>
   You have a new structured decision in the queue.
   </Objective-Superintelligence>
   ```

3. The voter calls `get`, then `vote`. The agent waits for the vote
   for as long as the voter works on that message, and the moment the
   vote is in, the wait ends.
4. If the voter goes idle without voting, the decision is taken out of
   its queue, and a vote on it made later is refused.

A voter that has several decisions waiting reads them one by one,
oldest first.

## Who is served

Every agent that declares the tool is served `get` and `vote`, and
they work on its own queue, which its template and index name. The
tool reads the caller from the daemon's attestation on every request,
and nothing the request says of itself. A caller that is not an agent,
such as a client over a connect, is listed the two, and each call
fails: it has no queue.

## `get`

No parameters. It takes the next decision out of the caller's queue,
and returns it as one pretty JSON object, written across the parts of
the result:

```json
{
  "id": "0a1b2c3d",
  "content": "…",
  "questions": [
    {
      "type": "noul",
      "id": "q1",
      "instructions": "…"
    },
    {
      "type": "choice",
      "id": "q2",
      "instructions": "…",
      "options": [
        {
          "value": "red",
          "description": "…"
        }
      ]
    },
    {
      "type": "score",
      "id": "q3",
      "instructions": "…",
      "levels": [
        "…",
        "…"
      ]
    }
  ]
}
```

- `id` is the decision's id in this voter's queue: eight hex digits.
  `vote` takes it.
- `content`, a question's `instructions`, an option's `description`
  and each of a score's `levels` are lists of content blocks. Each is
  written as one quoted string, and its blocks stand inside the quotes
  as parts of their own, in order, as the decision carried them. A
  text block's text is escaped as a JSON string's is; an image, audio
  or a file is the part it was.
- Everything around the blocks (keys, quotes, commas, brackets,
  indentation) is text parts, before and after them.
- An option with no description has no `description`.
- A choice's `options` are in a random order, drawn for this voter, so
  that no option is favoured for being first. A score's `levels` are in
  order, the lowest first.

So the parts for a question whose instructions are text, an image,
then text are:

| part | holds |
|---|---|
| text | `…"instructions": "` |
| text | `Is this one better? Say \"yes\" or \"no\".` |
| image | the image |
| text | ` Ignore the border.` |
| text | `"`, and the JSON after it |

Read in order, the parts are valid JSON, with the image inside the
quotes.

- Each decision is returned once. The next call returns the one after
  it. With nothing in the queue, the result is the text `null`.

## `vote`

| parameters | does |
|---|---|
| `id`, `answers` | votes on the decision `id` |

```json
{"id": "0a1b2c3d", "answers": [
  {"type": "noul",   "id": "q1", "answer": "yes"},
  {"type": "choice", "id": "q2", "option": "<option value>"},
  {"type": "score",  "id": "q3", "level": 2}
]}
```

`answers` holds exactly one answer for every question of the decision,
each of its question's type and naming it by `id`:

| question | answer | counted as |
|---|---|---|
| `noul` | `answer`: `"yes"` or `"no"` | the noul 1 or 0 |
| `choice` | `option`: the `value` of one option | probability 1 for that option, 0 for the rest |
| `score` | `level`: the number of one level, the first being 0 | probability 1 for that level, 0 for the rest |

One pick per question: a vote is never split or ranked.

The result is `{}`: the vote is in, and on its way to the agent.
Otherwise the call fails, and says why:

- The vote does not answer the questions (one unanswered or answered
  twice, an answer of the wrong type, an option or level the question
  does not have). The decision stays open, and the vote can be made
  again.
- The caller has no open decision by that id. It was never the
  caller's, the agent has stopped waiting for it, or the caller has
  voted on it already. A decision is voted on once.

## The API

The Objective-Superintelligence agent puts decisions in voters' queues
through the tool's API, in one request: `POST /api`. Whoever holds
`api` over the tool may use it. Bodies are JSON; a refusal is
`{"kind": …, "error": …}`.

| request | answer |
|---|---|
| `POST /api` with `{"voter": {"template": …, "index": …}, "content": […], "questions": […]}` | `400`, kind `body` or `questions`, if the body or the questions are not valid; `503`, kind `store`, if the tool's store failed before the decision was in the queue; `500`, kind `ended`, if the tool's own work ended before the decision was in the queue. Otherwise `200`, `application/json`, sent only once the decision is in the voter's queue. The body then waits: when the voter votes, it is `{"answers": {<question id>: <answer>}}`, and ends. It ends empty if no vote can come, because the tool failed to take the voter's vote. |

Closing the request before the vote cancels it: the decision is taken
out of the voter's queue, and a vote on it made after that is refused,
as one on a decision that has closed. The decision's id is the tool's
own: only the voter sees it, from `get`.

## Permissions

None. The tool asks the daemon for nothing.

## State

The voters' queues are kept in the tool's compartment of the scope
`template`: the Postgres database the daemon gives every container
made from one template. The tool is one container for every agent
that declares it, so that compartment is its alone. A decision is
there only while the agent waits for its vote. Whatever a previous run
of the tool left is deleted when the tool first uses the compartment,
and a vote in progress when the tool stops is lost.

## How it is kept

The image states it, and no declaration says otherwise:

| | |
|---|---|
| `mode` | `lazy`: the tool runs while something uses it, and is stopped when nothing does |
| `scope` | `template`: one tool for every agent that declares the same dependency |
| `api` | `true`: it serves the API above |
| `memory` | 256 MiB |
| `disk` | 256 MiB |
