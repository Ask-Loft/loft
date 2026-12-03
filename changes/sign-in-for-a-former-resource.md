---
kind: changed
---
A sign-in made for a former resource of a remote no longer reads as a lapsed one.

Where the authorization server refuses a refresh with `invalid_target`, `loft` says so and
names `loft remote login`, or `loft interface login <handle>`, and `loft remote set`,
`loft interface add` and `update` sign you in anew. `loft pull` reads a public document without
it. The `loft-spec` skill tells the agent to ask you to sign in again.
