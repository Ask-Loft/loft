---
name: yard-page
description: Give the person the address of the branch's Yard Log on the Yard page. Use when the person asks for the Yard page, its address or its link, or invokes this skill.
---

# The Yard page

The command verifies the branch's address and can start or recover the page when
automatic starts are allowed. A deliberate stop stays in effect.

Run exactly `loft yard page` once, from the working tree, with no options: it needs no caller,
so give it no `--host`, `--session` or other identity, unlike the other `loft yard` commands.
Give the person the words it prints as they are, the address included. Add nothing to them, and
run nothing more.

Where it gives no address, because no page server runs or because one runs but does not serve
this tree yet, give the person those words as they are too, and run nothing more: start no page
server yourself.
